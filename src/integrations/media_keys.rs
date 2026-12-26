//! Native OS media integration via souvlaki: Windows SMTC, Linux MPRIS
//! (via zbus) and macOS Now Playing. Events arrive on souvlaki's internal
//! thread and are forwarded through an mpsc channel the UI drains per tick.

use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
use std::ffi::c_void;
use std::sync::mpsc;
use std::time::Duration;

pub struct MediaKeys {
    controls: MediaControls,
    rx: mpsc::Receiver<MediaControlEvent>,
}

impl MediaKeys {
    /// `hwnd_raw` is the native window handle (required on Windows; the app
    /// supplies it once iced reports the raw window id). Pass `None` on
    /// Linux/macOS.
    pub fn new(hwnd_raw: Option<usize>) -> Result<MediaKeys, String> {
        #[cfg(target_os = "windows")]
        let hwnd = hwnd_raw.map(|p| p as *mut c_void);
        #[cfg(not(target_os = "windows"))]
        let hwnd = {
            let _ = hwnd_raw;
            None::<*mut c_void>
        };
        #[cfg(target_os = "windows")]
        if hwnd.is_none() {
            return Err("waiting for the native window handle".to_string());
        }

        let config = PlatformConfig {
            dbus_name: "aether",
            display_name: "AETHER",
            hwnd,
        };
        let mut controls =
            MediaControls::new(config).map_err(|e| format!("media controls unavailable: {e}"))?;
        let (tx, rx) = mpsc::channel::<MediaControlEvent>();
        controls
            .attach(move |event: MediaControlEvent| {
                let _ = tx.send(event);
            })
            .map_err(|e| format!("cannot attach media controls: {e}"))?;
        Ok(MediaKeys { controls, rx })
    }

    pub fn set_track(
        &mut self,
        title: &str,
        artist: &str,
        album: &str,
        cover_url: Option<String>,
        duration: Duration,
    ) {
        let cover = cover_url.as_deref();
        let _ = self.controls.set_metadata(MediaMetadata {
            title: Some(title),
            album: Some(album),
            artist: Some(artist),
            cover_url: cover,
            duration: Some(duration),
        });
    }

    pub fn set_playback(&mut self, playing: bool, position: Duration) {
        let playback = if playing {
            MediaPlayback::Playing { progress: Some(MediaPosition(position)) }
        } else {
            MediaPlayback::Paused { progress: Some(MediaPosition(position)) }
        };
        let _ = self.controls.set_playback(playback);
    }

    /// Non-blocking drain of OS media events.
    pub fn drain_events(&self) -> Vec<MediaControlEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }
}
