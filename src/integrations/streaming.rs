//! Ad-free online streaming.
//!
//! Search uses the Piped API (public Invidious-compatible instances). Playback
//! resolves audio through `yt-dlp` when available (downloads the best audio
//! track straight into the local cache — zero ads, seekable), and falls back
//! to downloading the Piped `audioStreams` URL with reqwest.

use crate::library::model::hash_str;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct OnlineTrack {
    pub title: String,
    pub artist: String,
    pub webpage_url: String,
    /// Direct audio URL from the Piped streams response (may expire).
    pub stream_url: Option<String>,
    pub duration_secs: f64,
    pub thumbnail: Option<String>,
}

const PIPED_INSTANCES: [&str; 3] = [
    "https://pipedapi.kavin.rocks",
    "https://pipedapi-libre.kavin.rocks",
    "https://api.piped.private.coffee",
];

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn http_client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("AETHER/0.2 (native desktop music player)")
        .build()
        .map_err(|e| format!("cannot build HTTP client: {e}"))
}

fn piped_get_json(client: &reqwest::blocking::Client, path: &str) -> Result<serde_json::Value, String> {
    let mut last_err = String::new();
    for base in PIPED_INSTANCES {
        let url = format!("{base}{path}");
        match client.get(&url).header("Accept", "application/json").send() {
            Ok(resp) if resp.status().is_success() => {
                return resp
                    .json()
                    .map_err(|e| format!("cannot parse Piped response: {e}"));
            }
            Ok(resp) => last_err = format!("Piped instance {base} returned HTTP {}", resp.status()),
            Err(e) => last_err = format!("Piped instance {base} unreachable: {e}"),
        }
    }
    Err(last_err)
}

/// Search songs via Piped. Blocking — call from a worker thread.
pub fn search_online(query: &str) -> Result<Vec<OnlineTrack>, String> {
    let client = http_client()?;
    let body = piped_get_json(
        &client,
        &format!("/search?q={}&filter=music_songs", urlencode(query)),
    )?;
    let items = body
        .get("items")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for item in items {
        let url = item.get("url").and_then(|v| v.as_str()).unwrap_or("");
        let webpage = if url.starts_with("http") {
            url.to_string()
        } else {
            format!("https://www.youtube.com{url}")
        };
        let video_id = url
            .split("v=")
            .nth(1)
            .map(|s| s.split('&').next().unwrap_or(s).to_string())
            .unwrap_or_default();
        out.push(OnlineTrack {
            title: item
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown Title")
                .to_string(),
            artist: item
                .get("uploaderName")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown Artist")
                .to_string(),
            webpage_url: webpage.clone(),
            stream_url: resolve_piped_stream(&client, &video_id),
            duration_secs: item.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0),
            thumbnail: item
                .get("thumbnail")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
        });
    }
    Ok(out)
}

/// Resolve the best direct audio URL for a video id via Piped `/streams`.
fn resolve_piped_stream(client: &reqwest::blocking::Client, video_id: &str) -> Option<String> {
    if video_id.is_empty() {
        return None;
    }
    let body = piped_get_json(client, &format!("/streams/{video_id}")).ok()?;
    let streams = body.get("audioStreams")?.as_array()?;
    let mut best: Option<(i64, String)> = None;
    for s in streams {
        let mime = s.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
        if !mime.starts_with("audio/") {
            continue;
        }
        let bitrate = s.get("bitrate").and_then(|v| v.as_i64()).unwrap_or(0);
        if let Some(url) = s.get("url").and_then(|v| v.as_str()) {
            if best.as_ref().map(|(b, _)| bitrate > *b).unwrap_or(true) {
                best = Some((bitrate, url.to_string()));
            }
        }
    }
    best.map(|(_, u)| u)
}

/// yt-dlp presence check (cached by the caller on startup).
pub fn yt_dlp_available() -> bool {
    Command::new("yt-dlp")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Download (or reuse) the cached audio file for an online track.
/// Prefers `yt-dlp -f bestaudio` unless `prefer_direct` is set (Piped
/// provider), then falls back to the direct Piped stream URL.
/// Blocking — call from a worker thread.
pub fn ensure_cached(
    track: &OnlineTrack,
    cache_dir: &Path,
    prefer_direct: bool,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(cache_dir)
        .map_err(|e| format!("cannot create stream cache {}: {e}", cache_dir.display()))?;
    let key = hash_str(&track.webpage_url);
    // Reuse an existing download for this URL.
    if let Ok(entries) = std::fs::read_dir(cache_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                if stem == key {
                    return Ok(p);
                }
            }
        }
    }

    // 1) yt-dlp direct download (best audio only, no ads ever).
    if !prefer_direct && yt_dlp_available() {
        let out_pattern = cache_dir.join(format!("{key}.%(ext)s"));
        let status = Command::new("yt-dlp")
            .args([
                "--no-playlist",
                "--no-warnings",
                "-f",
                "bestaudio/best",
                "-o",
            ])
            .arg(&out_pattern)
            .arg(&track.webpage_url)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .status();
        match status {
            Ok(s) if s.success() => {
                if let Ok(entries) = std::fs::read_dir(cache_dir) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.file_stem().and_then(|s| s.to_str()) == Some(key.as_str()) {
                            return Ok(p);
                        }
                    }
                }
            }
            Ok(_) => { /* fall through to HTTP download */ }
            Err(_) => { /* fall through */ }
        }
    }

    // 2) Direct HTTP download of the resolved stream URL.
    let url = track
        .stream_url
        .clone()
        .or_else(|| {
            let client = http_client().ok()?;
            let video_id = track
                .webpage_url
                .split("v=")
                .nth(1)
                .map(|s| s.split('&').next().unwrap_or(s).to_string())?;
            resolve_piped_stream(&client, &video_id)
        })
        .ok_or_else(|| {
            "cannot resolve an audio stream for this track (is yt-dlp installed?)".to_string()
        })?;
    let dest = cache_dir.join(format!("{key}.audio"));
    download_url(&url, &dest)?;
    Ok(dest)
}

pub fn download_url(url: &str, dest: &Path) -> Result<(), String> {
    let client = http_client()?;
    let mut resp = client
        .get(url)
        .send()
        .map_err(|e| format!("download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("download failed with HTTP {}", resp.status()));
    }
    let mut file = std::fs::File::create(dest)
        .map_err(|e| format!("cannot create cache file {}: {e}", dest.display()))?;
    let copied = std::io::copy(&mut resp, &mut file);
    match copied {
        Ok(_) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(dest);
            Err(format!("download failed: {e}"))
        }
    }
}

/// Total size of the stream cache (bytes), for the settings view.
pub fn cache_size_bytes(dir: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
    }
    total
}

/// Remove every file in the stream cache.
pub fn clear_cache(dir: &Path) -> Result<(), String> {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(())
}
