//! OS and network integrations: media keys (souvlaki), Discord Rich Presence,
//! synced lyrics (local .lrc + LRCLIB) and ad-free online streaming
//! (yt-dlp subprocess with Piped/Invidious API fallback).

pub mod discord_rpc;
pub mod lyrics;
pub mod media_keys;
pub mod streaming;
