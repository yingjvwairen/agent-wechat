//! Video capabilities and per-direction format negotiation for the calls socket.
use super::*;

const STANDARD: (u16, u16) = (640, 480);
const HD: (u16, u16) = (1920, 1080);

// This describes the local sender. Peers and relays can impose lower limits.
fn send_ceiling() -> (u16, u16) {
    static CEILING: OnceLock<(u16, u16)> = OnceLock::new();
    *CEILING.get_or_init(|| {
        if std::env::var("WX_CALL_HD_VIDEO").as_deref() == Ok("1") {
            HD
        } else {
            STANDARD
        }
    })
}

fn track_dimensions(
    video: &CallVideoCapabilities,
    is_send: bool,
    ceiling: (u16, u16),
) -> (u16, u16) {
    let (width, height) = if is_send { ceiling } else { STANDARD };
    (
        video.max_width.unwrap_or(STANDARD.0).clamp(64, width),
        video.max_height.unwrap_or(STANDARD.1).clamp(64, height),
    )
}

impl CallService {
    fn to_codec(codec: CallVideoCodec) -> wechat_calls::video_codec::VideoCodec {
        match codec {
            CallVideoCodec::H265 => wechat_calls::video_codec::VideoCodec::H265,
            CallVideoCodec::H264 => wechat_calls::video_codec::VideoCodec::H264,
            CallVideoCodec::Jpeg => wechat_calls::video_codec::VideoCodec::Jpeg,
        }
    }
    fn from_codec(codec: wechat_calls::video_codec::VideoCodec) -> CallVideoCodec {
        match codec {
            wechat_calls::video_codec::VideoCodec::H265 => CallVideoCodec::H265,
            wechat_calls::video_codec::VideoCodec::H264 => CallVideoCodec::H264,
            wechat_calls::video_codec::VideoCodec::Jpeg => CallVideoCodec::Jpeg,
        }
    }
    pub(super) fn host_video_capabilities(
        capabilities: CallCapabilities,
    ) -> Option<CallVideoCapabilities> {
        if !capabilities.direct_video && !capabilities.conference_video {
            return None;
        }
        let host = wechat_calls::video_codec::probe_video_capabilities();
        let (width, height) = send_ceiling();
        Some(CallVideoCapabilities {
            send_codecs: host
                .supported_send_codecs()
                .into_iter()
                .map(Self::from_codec)
                .collect(),
            receive_codecs: host
                .supported_receive_codecs()
                .into_iter()
                .map(Self::from_codec)
                .collect(),
            max_width: Some(width),
            max_height: Some(height),
            max_fps: Some(15),
        })
    }
    pub(super) fn validate_video_capabilities(video: &CallVideoCapabilities) -> Result<()> {
        if video.send_codecs.len() > 8 || video.receive_codecs.len() > 8 {
            return Err(error(CallErrorCode::InvalidRequest));
        }
        for list in [&video.send_codecs, &video.receive_codecs] {
            for (index, codec) in list.iter().enumerate() {
                if list[..index].contains(codec) {
                    return Err(error(CallErrorCode::InvalidRequest));
                }
            }
        }
        if video.max_width.is_some_and(|w| !(64..=1920).contains(&w))
            || video.max_height.is_some_and(|h| !(64..=1080).contains(&h))
            || video.max_fps.is_some_and(|fps| !(1..=60).contains(&fps))
        {
            return Err(error(CallErrorCode::InvalidRequest));
        }
        Ok(())
    }
    pub(super) fn negotiate_video_format(
        wire: CallVideoCodec,
        client_video: Option<&CallVideoCapabilities>,
        is_send: bool,
    ) -> Option<CallVideoFormat> {
        let video = client_video?;
        let codecs = if is_send {
            &video.send_codecs
        } else {
            &video.receive_codecs
        };
        if codecs.is_empty() {
            return None;
        }
        let host = wechat_calls::video_codec::probe_video_capabilities();
        let wanted: Vec<_> = codecs.iter().copied().map(Self::to_codec).collect();
        let (selected, passthrough) = wechat_calls::video_codec::negotiate_video_codec(
            Self::to_codec(wire),
            &wanted,
            &host,
            is_send,
        )?;
        let codec = Self::from_codec(selected);
        let (max_width, max_height) = track_dimensions(video, is_send, send_ceiling());
        let max_fps = video.max_fps.unwrap_or(15).clamp(1, 15);
        Some(CallVideoFormat {
            codec,
            mode: if passthrough {
                CallVideoMode::Passthrough
            } else {
                CallVideoMode::Transcoded
            },
            max_width,
            max_height,
            max_fps,
            bitrate_kbps: (!passthrough && codec != CallVideoCodec::Jpeg)
                .then(|| crate::calls::video_bitrate_kbps(max_width, max_height)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hd_needs_a_client_request_and_only_affects_outbound_video() {
        let mut caps = CallVideoCapabilities {
            send_codecs: vec![CallVideoCodec::H264],
            receive_codecs: vec![CallVideoCodec::H264],
            max_width: None,
            max_height: None,
            max_fps: Some(30),
        };
        assert_eq!(track_dimensions(&caps, true, HD), STANDARD);
        for (width, height, kbps) in [
            (320, 240, 500),
            (640, 480, 500),
            (1280, 720, 2000),
            (1920, 1080, 3500),
        ] {
            caps.max_width = Some(width);
            caps.max_height = Some(height);
            CallService::validate_video_capabilities(&caps).unwrap();
            let sd = (width.min(640), height.min(480));
            assert_eq!(track_dimensions(&caps, true, STANDARD), sd);
            assert_eq!(track_dimensions(&caps, false, HD), sd);
            assert_eq!(track_dimensions(&caps, true, HD), (width, height));
            assert_eq!(crate::calls::video_bitrate_kbps(width, height), kbps);
            let format =
                CallService::negotiate_video_format(CallVideoCodec::H264, Some(&caps), true)
                    .unwrap();
            assert_eq!(
                (format.max_width, format.max_height),
                track_dimensions(&caps, true, send_ceiling())
            );
            assert_eq!(format.max_fps, 15);
        }
    }
}
