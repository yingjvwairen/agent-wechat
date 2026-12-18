---
"@agent-wechat/cli": minor
"@agent-wechat/rust-crates": minor
---

Allow clients to negotiate outgoing video up to 1920 × 1080 at 15 fps when the daemon starts with `WX_CALL_HD_VIDEO=1`. The receive and default send negotiation limits stay at 640 × 480. When transcoding HD video, the daemon fits the negotiated long and short edges after rotation. Actual playback depends on the receiving client and network.
