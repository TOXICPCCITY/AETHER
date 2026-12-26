//! Discord Rich Presence on its own thread (IPC must never block the UI).
//! The app sends track changes over a channel; the thread reconnects lazily
//! whenever Discord is running.

use discord_rich_presence::activity::{Activity, Assets, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;

enum Cmd {
    Set { title: String, artist: String, album: String, started_ms: i64, ends_ms: Option<i64> },
    Clear,
    Shutdown,
}

pub struct DiscordRpc {
    tx: mpsc::Sender<Cmd>,
    handle: Option<JoinHandle<()>>,
    pub connected: Arc<AtomicBool>,
}

impl DiscordRpc {
    pub fn new(app_id: String) -> DiscordRpc {
        let (tx, rx) = mpsc::channel::<Cmd>();
        let connected = Arc::new(AtomicBool::new(false));
        let connected_thread = Arc::clone(&connected);
        let handle = std::thread::Builder::new()
            .name("aether-discord".to_string())
            .spawn(move || rpc_loop(app_id, rx, connected_thread))
            .ok();
        DiscordRpc { tx, handle, connected }
    }

    pub fn set_track(&self, title: &str, artist: &str, album: &str, started_ms: i64, ends_ms: Option<i64>) {
        let _ = self.tx.send(Cmd::Set {
            title: title.to_string(),
            artist: artist.to_string(),
            album: album.to_string(),
            started_ms,
            ends_ms,
        });
    }

    pub fn clear(&self) {
        let _ = self.tx.send(Cmd::Clear);
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }
}

impl Drop for DiscordRpc {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn rpc_loop(app_id: String, rx: mpsc::Receiver<Cmd>, connected: Arc<AtomicBool>) {
    if app_id.trim().is_empty() || app_id.trim() == "0" {
        // No application registered: just drain commands until shutdown.
        while let Ok(cmd) = rx.recv() {
            if matches!(cmd, Cmd::Shutdown) {
                break;
            }
        }
        return;
    }
    let mut client = DiscordIpcClient::new(&app_id);
    let mut is_connected = false;
    loop {
        let cmd = match rx.recv() {
            Ok(c) => c,
            Err(_) => break,
        };
        match cmd {
            Cmd::Shutdown => {
                if is_connected {
                    let _ = client.clear_activity();
                    let _ = client.close();
                }
                break;
            }
            Cmd::Clear => {
                if is_connected {
                    let _ = client.clear_activity();
                }
            }
            Cmd::Set { title, artist, album, started_ms, ends_ms } => {
                if !is_connected {
                    is_connected = client.connect().is_ok();
                    connected.store(is_connected, Ordering::Relaxed);
                    if !is_connected {
                        continue;
                    }
                }
                let mut timestamps = Timestamps::new().start(started_ms);
                if let Some(end) = ends_ms {
                    timestamps = timestamps.end(end);
                }
                let activity = Activity::new()
                    .state(artist)
                    .details(title)
                    .assets(
                        Assets::new()
                            .large_image("cover")
                            .large_text(if album.is_empty() { "AETHER" } else { album.as_str() })
                            .small_image("aether")
                            .small_text("AETHER player"),
                    )
                    .timestamps(timestamps);
                if client.set_activity(activity).is_err() {
                    // Connection dropped — reconnect on the next track change.
                    is_connected = false;
                    connected.store(false, Ordering::Relaxed);
                }
            }
        }
    }
}
