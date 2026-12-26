//! Ad-free online streaming.
//!
//! Search uses the Piped API (public Invidious-compatible instances). Playback
//! resolves audio through `yt-dlp` when available (downloads the best audio
//! track straight into the local cache — zero ads, seekable), and falls back
//! to downloading the Piped `audioStreams` URL with reqwest.

use crate::library::model::hash_str;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Prevent a console window flashing on Windows when spawning yt-dlp.
fn configure_no_window(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = cmd;
}

/// Locate `yt-dlp`. GUI apps on Windows often inherit a stale `PATH`
/// (Explorer started before yt-dlp was installed), so besides `PATH` we
/// also check the well-known install spots (winget, pip --user, scoop-style
/// dirs, chocolatey). Override with the `AETHER_YT_DLP` env var.
pub fn find_yt_dlp() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND.get_or_init(find_yt_dlp_uncached).clone()
}

fn find_yt_dlp_uncached() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("AETHER_YT_DLP") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    #[cfg(windows)]
    let names: [&str; 3] = ["yt-dlp.exe", "yt-dlp.bat", "yt-dlp"];
    #[cfg(not(windows))]
    let names: [&str; 1] = ["yt-dlp"];

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in names {
                let cand = dir.join(name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }

    let mut extra_dirs: Vec<PathBuf> = Vec::new();
    if let Some(home) = dirs::home_dir() {
        extra_dirs.push(home.join(".local").join("bin"));
    }
    #[cfg(windows)]
    {
        if let Some(local) = dirs::data_local_dir() {
            // winget: %LOCALAPPDATA%\Microsoft\WinGet\Packages\<pkg>-<hash>\yt-dlp.exe
            let pkgs = local.join("Microsoft").join("WinGet").join("Packages");
            if let Ok(entries) = std::fs::read_dir(&pkgs) {
                for e in entries.flatten() {
                    extra_dirs.push(e.path());
                }
            }
            // pip (per-user Python): %LOCALAPPDATA%\Programs\Python\Python3xx\Scripts
            let py_dir = local.join("Programs").join("Python");
            if let Ok(entries) = std::fs::read_dir(&py_dir) {
                for e in entries.flatten() {
                    extra_dirs.push(e.path().join("Scripts"));
                }
            }
        }
        if let Some(roaming) = dirs::data_dir() {
            let py_dir = roaming.join("Python");
            if let Ok(entries) = std::fs::read_dir(&py_dir) {
                for e in entries.flatten() {
                    extra_dirs.push(e.path().join("Scripts"));
                }
            }
        }
        extra_dirs.push(PathBuf::from(r"C:\ProgramData\chocolatey\bin"));
    }
    #[cfg(not(windows))]
    {
        extra_dirs.push(PathBuf::from("/opt/homebrew/bin"));
        extra_dirs.push(PathBuf::from("/usr/local/bin"));
    }
    for dir in extra_dirs {
        for name in names {
            let cand = dir.join(name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

struct CmdOutput {
    success: bool,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Run a command with a hard timeout (kills the child on expiry). stdout and
/// stderr must already be piped by the caller if wanted. Without this, a
/// stalled yt-dlp wedges online search/playback forever.
fn run_timed(cmd: &mut Command, timeout: Duration) -> Result<CmdOutput, String> {
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to start process: {e}"))?;
    let out_thread = child.stdout.take().map(|mut so| {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            let _ = so.read_to_end(&mut v);
            v
        })
    });
    let err_thread = child.stderr.take().map(|mut se| {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            let _ = se.read_to_end(&mut v);
            v
        })
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("timed out after {}s", timeout.as_secs()));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(format!("waiting on process failed: {e}")),
        }
    };
    let stdout = out_thread.map(|t| t.join().unwrap_or_default()).unwrap_or_default();
    let stderr = err_thread.map(|t| t.join().unwrap_or_default()).unwrap_or_default();
    Ok(CmdOutput {
        success: status.success(),
        stdout,
        stderr,
    })
}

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
        .timeout(std::time::Duration::from_secs(6))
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

/// Search songs. Preferred path is YouTube via `yt-dlp` (`ytsearch10:`),
/// falling back to the Piped API. Blocking — call from a worker thread.
fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max).collect();
        format!("{cut}…")
    }
}

pub fn search_online(query: &str) -> Result<Vec<OnlineTrack>, String> {
    let have_ytdlp = yt_dlp_available();
    if have_ytdlp {
        match search_ytdlp(query) {
            Ok(results) if !results.is_empty() => return Ok(results),
            Ok(_) => {
                return Err("YouTube returned no results for that search.".to_string());
            }
            Err(e) => {
                // Fall through to Piped; report the yt-dlp failure if that also fails.
                return match search_piped(query) {
                    Ok(results) => Ok(results),
                    Err(_) => Err(format!(
                        "YouTube search failed: {}",
                        shorten(e.trim(), 150)
                    )),
                };
            }
        }
    }
    match search_piped(query) {
        Ok(results) => Ok(results),
        Err(_) => Err(
            "No online source available: yt-dlp isn't installed and the Piped fallback              is unreachable. Install yt-dlp (`winget install yt-dlp.yt-dlp`), restart              AETHER, then search again."
                .to_string(),
        ),
    }
}

/// Search YouTube through a `yt-dlp` subprocess (flat playlist, JSON lines).
fn search_ytdlp(query: &str) -> Result<Vec<OnlineTrack>, String> {
    let exe = find_yt_dlp().ok_or_else(|| "yt-dlp executable not found".to_string())?;
    let search_arg = format!("ytsearch10:{query}");
    let mut cmd = Command::new(exe);
    cmd.args(["--flat-playlist", "--no-warnings", "--no-playlist", "--socket-timeout", "15", "-j"])
        .arg(&search_arg)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    configure_no_window(&mut cmd);
    let output = run_timed(&mut cmd, Duration::from_secs(30))?;
    if !output.success {
        let tail = String::from_utf8_lossy(&output.stderr);
        let tail = tail.lines().last().unwrap_or("yt-dlp search failed");
        return Err(shorten(tail.trim(), 150));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut out = Vec::new();
    for line in text.lines() {
        let v: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let video_id = v.get("id").and_then(|x| x.as_str()).unwrap_or("");
        if video_id.is_empty() {
            continue;
        }
        let webpage = v
            .get("webpage_url")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("https://www.youtube.com/watch?v={video_id}"));
        let artist = ["uploader", "channel", "creator"]
            .iter()
            .find_map(|k| v.get(*k).and_then(|x| x.as_str()).filter(|s| !s.is_empty()))
            .unwrap_or("Unknown Artist")
            .to_string();
        let title = v
            .get("title")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Unknown Title")
            .to_string();
        let thumbnail = v
            .get("thumbnail")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string())
            .or_else(|| {
                v.get("thumbnails")
                    .and_then(|x| x.as_array())
                    .and_then(|arr| arr.last())
                    .and_then(|t| t.get("url"))
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string())
            });
        out.push(OnlineTrack {
            title,
            artist,
            webpage_url: webpage,
            stream_url: None,
            duration_secs: v.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0),
            thumbnail,
        });
    }
    Ok(out)
}

/// Query every Piped instance in parallel; first success wins. The public
/// instances are flaky — sequential probing used to cost up to 3x the
/// request timeout before failing.
fn piped_search_json(path: &str) -> Result<serde_json::Value, String> {
    let (tx, rx) = std::sync::mpsc::channel::<Result<serde_json::Value, String>>();
    for base in PIPED_INSTANCES {
        let tx = tx.clone();
        let path = path.to_string();
        std::thread::spawn(move || {
            let result = (|| -> Result<serde_json::Value, String> {
                let client = http_client()?;
                let url = format!("{base}{path}");
                let resp = client
                    .get(&url)
                    .header("Accept", "application/json")
                    .send()
                    .map_err(|e| format!("{base} unreachable"))?;
                if !resp.status().is_success() {
                    return Err(format!("{base} returned HTTP {}", resp.status()));
                }
                resp.json()
                    .map_err(|e| format!("{base} returned unreadable JSON: {e}"))
            })();
            let _ = tx.send(result);
        });
    }
    drop(tx);
    let mut last_err = "all Piped instances failed".to_string();
    let deadline = Instant::now() + Duration::from_secs(7);
    while Instant::now() < deadline {
        let remaining = deadline - Instant::now();
        match rx.recv_timeout(remaining) {
            Ok(Ok(v)) => return Ok(v),
            Ok(Err(e)) => last_err = e,
            Err(_) => break,
        }
    }
    Err(last_err)
}

/// Search songs via Piped. Blocking — call from a worker thread.
fn search_piped(query: &str) -> Result<Vec<OnlineTrack>, String> {
    let body = piped_search_json(&format!(
        "/search?q={}&filter=music_songs",
        urlencode(query)
    ))?;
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
            webpage_url: webpage,
            // Resolved lazily at play time (see ensure_cached).
            stream_url: None,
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
    let Some(exe) = find_yt_dlp() else {
        return false;
    };
    let mut cmd = Command::new(exe);
    cmd.arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    configure_no_window(&mut cmd);
    run_timed(&mut cmd, Duration::from_secs(5))
        .map(|o| o.success)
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
    if !prefer_direct {
        if let Some(exe) = find_yt_dlp() {
            let out_pattern = cache_dir.join(format!("{key}.%(ext)s"));
            let mut dl_cmd = Command::new(exe);
            dl_cmd
                .args([
                    "--no-playlist",
                    "--no-warnings",
                    "--socket-timeout",
                    "20",
                    "-f",
                    "bestaudio/best",
                    "-o",
                ])
                .arg(&out_pattern)
                .arg(&track.webpage_url)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped());
            configure_no_window(&mut dl_cmd);
            if let Ok(o) = run_timed(&mut dl_cmd, Duration::from_secs(180)) {
                if o.success {
                    if let Ok(entries) = std::fs::read_dir(cache_dir) {
                        for entry in entries.flatten() {
                            let p = entry.path();
                            if p.file_stem().and_then(|s| s.to_str()) == Some(key.as_str()) {
                                return Ok(p);
                            }
                        }
                    }
                }
            }
            // fall through to HTTP download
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
    // Full-song downloads need a much longer budget than API calls.
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .user_agent("AETHER/0.2 (native desktop music player)")
        .build()
        .map_err(|e| format!("cannot build HTTP client: {e}"))?;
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
