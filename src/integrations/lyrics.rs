//! Synced lyrics: local `.lrc` files next to the audio, plus LRCLIB lookup.

use std::path::Path;

#[derive(Debug, Clone)]
pub struct LyricLine {
    pub time_secs: f64,
    pub text: String,
}

/// Parse LRC content (`[mm:ss.xx] text`, multiple stamps per line allowed).
pub fn parse_lrc(content: &str) -> Vec<LyricLine> {
    let mut out: Vec<LyricLine> = Vec::new();
    for raw in content.lines() {
        let line = raw.trim();
        if !line.starts_with('[') {
            continue;
        }
        // Collect every leading [..] tag.
        let mut rest = line;
        let mut stamps: Vec<f64> = Vec::new();
        while let Some(end) = rest.find(']') {
            if !rest.starts_with('[') {
                break;
            }
            let tag = &rest[1..end];
            match parse_stamp(tag) {
                Some(t) => stamps.push(t),
                None => {
                    // Metadata tag like [ar:...] — stop consuming stamps.
                    rest = &rest[end + 1..];
                    stamps.clear();
                    continue;
                }
            }
            rest = &rest[end + 1..];
            if !rest.starts_with('[') {
                break;
            }
        }
        let text = rest.trim().to_string();
        for t in stamps {
            out.push(LyricLine { time_secs: t, text: text.clone() });
        }
    }
    out.sort_by(|a, b| a.time_secs.partial_cmp(&b.time_secs).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn parse_stamp(tag: &str) -> Option<f64> {
    let (mm, rest) = tag.split_once(':')?;
    let mm: f64 = mm.trim().parse().ok()?;
    let (ss, frac) = match rest.split_once('.') {
        Some((s, f)) => (s, f),
        None => (rest, ""),
    };
    let ss: f64 = ss.trim().parse().ok()?;
    let mut frac_secs = 0.0f64;
    if !frac.is_empty() {
        let digits: String = frac.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(v) = digits.parse::<f64>() {
            frac_secs = v / 10f64.powi(digits.len() as i32);
        }
    }
    Some(mm * 60.0 + ss + frac_secs)
}

/// Load a `.lrc` file sitting next to the audio file (same stem).
pub fn load_local_lrc(audio_path: &Path) -> Option<Vec<LyricLine>> {
    let lrc = audio_path.with_extension("lrc");
    let content = std::fs::read_to_string(&lrc).ok()?;
    let lines = parse_lrc(&content);
    if lines.is_empty() {
        None
    } else {
        Some(lines)
    }
}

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

/// Fetch synced lyrics from LRCLIB. Blocking — call from a worker thread.
pub fn fetch_lrclib(
    title: &str,
    artist: &str,
    album: &str,
    duration_secs: f64,
) -> Result<Vec<LyricLine>, String> {
    let duration = duration_secs.round() as i64;
    let url = format!(
        "https://lrclib.net/api/get?track_name={}&artist_name={}&album_name={}&duration={}",
        urlencode(title),
        urlencode(artist),
        urlencode(album),
        duration
    );
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent("AETHER/0.2 (https://github.com/TOXICPCCITY/AETHER)")
        .build()
        .map_err(|e| format!("cannot build HTTP client: {e}"))?;
    let resp = client
        .get(&url)
        .header("Accept", "application/json")
        .send()
        .map_err(|e| format!("LRCLIB request failed: {e}"))?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("No synced lyrics found on LRCLIB for this track.".to_string());
    }
    if !resp.status().is_success() {
        return Err(format!("LRCLIB returned HTTP {}", resp.status()));
    }
    let body: serde_json::Value = resp
        .json()
        .map_err(|e| format!("cannot parse LRCLIB response: {e}"))?;
    let synced = body
        .get("syncedLyrics")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if synced.trim().is_empty() {
        return Err("LRCLIB has no synced lyrics for this track.".to_string());
    }
    let lines = parse_lrc(synced);
    if lines.is_empty() {
        Err("LRCLIB lyrics could not be parsed.".to_string())
    } else {
        Ok(lines)
    }
}

/// Index of the active line at `position_secs` (last stamp <= position).
pub fn active_line(lines: &[LyricLine], position_secs: f64) -> usize {
    let mut idx = 0usize;
    for (i, line) in lines.iter().enumerate() {
        if line.time_secs <= position_secs {
            idx = i;
        } else {
            break;
        }
    }
    idx
}
