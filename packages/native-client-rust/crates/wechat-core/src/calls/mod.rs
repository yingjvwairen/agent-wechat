//! Call ownership, WebSocket media coordination and native workers.
//!
//! The normal Core registers one native backend for its admitted accounts.
//! Workers start only for current authorized call commands or incoming offers.
//! Video is unavailable. Conference handling is under isolated validation.

pub mod notifications;

pub mod ownership;

pub mod service;

pub mod authority;

pub(crate) mod native;
pub mod sync_clock;

fn video_bitrate_kbps(width: u16, height: u16) -> u32 {
    match width.max(height) {
        0..=640 => 500,
        641..=1280 => 2000,
        _ => 3500,
    }
}

#[doc(hidden)]
pub mod pcm_envelope;
