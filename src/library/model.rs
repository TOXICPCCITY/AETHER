//! Shared data model for the desktop library.

use std::path::PathBuf;

/// Where a track's audio comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackSource {
    /// A file on disk (also used for already-downloaded stream caches).
    Local,
    /// An online stream identified by its watch-page URL. `cache_path` is set
    /// once the audio has been downloaded into the local stream cache.
    Remote { webpage: String, cache_path: Option<PathBuf> },
}

impl TrackSource {
    pub fn is_remote(&self) -> bool {
        matches!(self, TrackSource::Remote { .. })
    }

    pub fn webpage(&self) -> Option<&str> {
        match self {
            TrackSource::Remote { webpage, .. } => Some(webpage.as_str()),
            TrackSource::Local => None,
        }
    }
}

/// One playable item in the library or the queue.
#[derive(Debug, Clone)]
pub struct Track {
    pub id: String,
    /// Local file path. Empty for remote tracks that have not been cached yet.
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub genre: String,
    pub year: u32,
    pub track_no: u32,
    pub duration_secs: f64,
    pub sample_rate: u32,
    pub channels: u16,
    pub bitrate_kbps: u32,
    /// Cached cover-art file (extracted during scanning), if any.
    pub cover_path: Option<PathBuf>,
    /// Track ReplayGain value in dB, when present in the tags.
    pub replay_gain_db: Option<f32>,
    pub favorite: bool,
    pub play_count: u64,
    pub last_played_ms: i64,
    pub source: TrackSource,
}

impl Track {
    pub fn new_local(path: PathBuf) -> Track {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Unknown Title".to_string());
        Track {
            id: id_for_path(&path),
            path,
            title: stem,
            artist: "Unknown Artist".to_string(),
            album: "Unknown Album".to_string(),
            album_artist: String::new(),
            genre: String::new(),
            year: 0,
            track_no: 0,
            duration_secs: 0.0,
            sample_rate: 0,
            channels: 0,
            bitrate_kbps: 0,
            cover_path: None,
            replay_gain_db: None,
            favorite: false,
            play_count: 0,
            last_played_ms: 0,
            source: TrackSource::Local,
        }
    }

    /// The playback path: the local file, or the downloaded stream cache.
    pub fn playback_path(&self) -> Option<&PathBuf> {
        match &self.source {
            TrackSource::Local => Some(&self.path),
            TrackSource::Remote { cache_path, .. } => cache_path.as_ref(),
        }
    }

    pub fn display_artist(&self) -> &str {
        if self.artist.trim().is_empty() {
            "Unknown Artist"
        } else {
            &self.artist
        }
    }

    pub fn duration_label(&self) -> String {
        format_time(self.duration_secs)
    }
}

/// Format seconds as `m:ss` (or `h:mm:ss` past an hour).
pub fn format_time(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "0:00".to_string();
    }
    let total = secs.round() as u64;
    let s = total % 60;
    let m = (total / 60) % 60;
    let h = total / 3600;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// A user playlist (ordered track ids into the library / queue entries).
#[derive(Debug, Clone)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub track_ids: Vec<String>,
    pub created_ms: i64,
}

/// Stable short id for a filesystem path (FNV-1a over the lossy path string,
/// mixed with the std hasher for avalanche). Deterministic across runs.
pub fn id_for_path(path: &std::path::Path) -> String {
    hash_str(&path.to_string_lossy())
}

pub fn hash_str(s: &str) -> String {
    // FNV-1a 64-bit.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}
