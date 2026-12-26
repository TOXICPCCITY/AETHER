//! Parallel folder scanning: walks the library roots, extracts tags and
//! embedded cover art with `lofty`, and caches thumbnails on disk.

use super::model::{id_for_path, Track};
use lofty::prelude::*;
use lofty::probe::Probe;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct ScanResult {
    pub tracks: Vec<Track>,
    pub files: usize,
    pub errors: usize,
}

const AUDIO_EXTS: [&str; 14] = [
    "mp3", "flac", "ogg", "oga", "opus", "m4a", "aac", "mp4", "wav", "webm", "mkv", "mka", "aif",
    "aiff",
];

pub fn is_audio_file(path: &Path) -> bool {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => AUDIO_EXTS.contains(&ext.to_ascii_lowercase().as_str()),
        None => false,
    }
}

/// Scan every folder in parallel. Never panics on unreadable files: they are
/// counted in `errors` and skipped.
pub fn scan_folders(folders: &[PathBuf], cover_cache: &Path) -> Result<ScanResult, String> {
    std::fs::create_dir_all(cover_cache)
        .map_err(|e| format!("cannot create cover cache {}: {e}", cover_cache.display()))?;

    let mut paths: Vec<PathBuf> = Vec::new();
    for folder in folders {
        if !folder.exists() {
            continue;
        }
        for entry in WalkDir::new(folder).follow_links(false).into_iter().filter_map(|e| e.ok()) {
            let p = entry.path();
            if p.is_file() && is_audio_file(p) {
                paths.push(p.to_path_buf());
            }
        }
    }
    let files = paths.len();
    let cover_cache = cover_cache.to_path_buf();
    let results: Vec<Option<Track>> = paths
        .par_iter()
        .map(|p| read_one(p, &cover_cache))
        .collect();
    let mut tracks = Vec::with_capacity(results.len());
    let mut errors = 0usize;
    for r in results {
        match r {
            Some(t) => tracks.push(t),
            None => errors += 1,
        }
    }
    tracks.sort_by(|a, b| {
        a.artist
            .to_ascii_lowercase()
            .cmp(&b.artist.to_ascii_lowercase())
            .then_with(|| a.album.to_ascii_lowercase().cmp(&b.album.to_ascii_lowercase()))
            .then_with(|| a.track_no.cmp(&b.track_no))
            .then_with(|| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()))
    });
    Ok(ScanResult { tracks, files, errors })
}

fn read_one(path: &Path, cover_cache: &Path) -> Option<Track> {
    let tagged = Probe::open(path).ok()?.read().ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
    let props = tagged.properties();

    let stem_title = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Unknown Title".to_string());
    let parent_album = path
        .parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();

    let mut track = Track::new_local(path.to_path_buf());
    if let Some(tag) = tag {
        track.title = non_empty(tag.title(), stem_title);
        track.artist = non_empty(tag.artist(), "Unknown Artist".to_string());
        track.album = non_empty(tag.album(), parent_album);
        track.album_artist = tag
            .get_string(ItemKey::AlbumArtist)
            .map(|s| s.to_string())
            .unwrap_or_default();
        track.genre = tag.genre().unwrap_or_default().to_string();
        track.track_no = tag.track().unwrap_or(0);
        track.year = tag
            .get_string(ItemKey::Year)
            .and_then(|s| s.trim().get(..4))
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        track.replay_gain_db = tag
            .get_string(ItemKey::ReplayGainTrackGain)
            .and_then(|s| s.trim().trim_end_matches("dB").trim().parse::<f32>().ok());

        if let Some(pic) = tag
            .get_picture_type(PictureType::CoverFront)
            .or_else(|| tag.pictures().first())
        {
            track.cover_path = cache_cover(pic.data(), cover_cache);
        }
    } else {
        track.album = parent_album;
    }

    track.duration_secs = props.duration().as_secs_f64();
    track.sample_rate = props.sample_rate().unwrap_or(0);
    track.channels = props.channels().unwrap_or(0) as u16;
    track.bitrate_kbps = props.audio_bitrate().unwrap_or(0);
    Some(track)
}

fn non_empty(v: Option<&str>, fallback: String) -> String {
    match v {
        Some(s) if !s.trim().is_empty() => s.trim().to_string(),
        _ => fallback,
    }
}

/// Write embedded cover bytes to the cache once (content-addressed), returning
/// the file path. Sniffs the image format from magic bytes.
fn cache_cover(bytes: &[u8], dir: &Path) -> Option<PathBuf> {
    if bytes.is_empty() || bytes.len() > 16 * 1024 * 1024 {
        return None;
    }
    let ext = sniff_image_ext(bytes)?;
    let name = format!("{}.{}", hash_bytes(bytes), ext);
    let dest = dir.join(&name);
    if !dest.exists() {
        std::fs::write(&dest, bytes).ok()?;
    }
    Some(dest)
}

fn hash_bytes(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes.iter().step_by(997).take(8192) {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    // Include the length so different images sharing a sampled prefix differ.
    hash ^= bytes.len() as u64;
    hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    format!("{hash:016x}")
}

fn sniff_image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xff, 0xd8]) {
        Some("jpg")
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if bytes.starts_with(b"GIF8") {
        Some("gif")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        Some("jpg")
    }
}

/// Id helper re-exported for the app layer (stable across rescans).
pub fn track_id_for(path: &Path) -> String {
    id_for_path(path)
}
