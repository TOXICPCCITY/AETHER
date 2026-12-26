//! AETHER desktop application: Elm-style state machine for iced.
//!
//! The `Aether` struct owns all UI state. `Message` is the single enum of
//! everything that can happen (user input, engine events, async results).
//! Long-running work (scanning, downloads, lyrics, cover analysis) runs in
//! `Task::perform` + `spawn_blocking` so the UI thread never blocks; results
//! come back as messages. Audio itself lives on its own threads (see
//! `audio::engine`); this module only steers it.

use crate::audio::dsp::EqParams;
use crate::audio::AudioEngine;
use crate::integrations::discord_rpc::DiscordRpc;
use crate::integrations::lyrics::{self, LyricLine};
use crate::integrations::media_keys::MediaKeys;
use crate::integrations::streaming::{self, OnlineTrack};
use crate::library::db::LibraryDb;
use crate::library::model::{format_time, hash_str, Playlist, Track, TrackSource};
use crate::library::scanner;
use crate::library::search::LibrarySearch;
use crate::ui::theme::{alt_container, Palette, BORDER, Color, SURFACE, SURFACE_ALT, TEXT, TEXT_DIM, TEXT_FAINT};
use crate::Config;
use iced::event::{self, Event};
use iced::keyboard::{self, key};
use iced::mouse;
use iced::widget::image::Handle as ImageHandle;
use iced::widget::{button, column, container, mouse_area, row, scrollable, stack, text, text_input};
use iced::window;
use iced::{Alignment, Element, Fill, Length, Size, Subscription, Task, Theme};
use serde::{Deserialize, Serialize};
use souvlaki::MediaControlEvent;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub use crate::ui::views::track_list::ROW_H;

// ---------------------------------------------------------------------------
// Public enums
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewKind {
    Home,
    Search,
    Liked,
    Library,
    Album(String),
    Artist(String),
    Playlist(String),
    Equalizer,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ListId {
    All,
    Library,
    Liked,
    Recent,
    Search,
    Album(String),
    Artist(String),
    Playlist(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelKind {
    Hidden,
    Queue,
    Lyrics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub id: u64,
    pub text: String,
    pub kind: ToastKind,
    pub created: Instant,
}

#[derive(Debug, Clone)]
pub struct AlbumGroup {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub cover_path: Option<PathBuf>,
    pub year: u32,
    pub track_indices: Vec<usize>,
}

#[derive(Debug)]
pub struct QueueDrag {
    pub index: usize,
    pub start_y: Option<f32>,
    pub current_y: Option<f32>,
}

// ---------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum Message {
    // Window / shell
    WindowEvent(window::Id, window::Event),
    WindowRawId(u64),
    MaximizedSet(bool),
    TitlePress,
    WindowMinimize,
    WindowMaximizeToggle,
    WindowClose,
    MiniToggle,
    ToggleSidebar,
    ToggleRightPanel(PanelKind),
    Navigate(ViewKind),
    ToastDismiss(u64),
    // Playback transport
    TogglePlay,
    NextTrack,
    PrevTrack,
    ShuffleToggle,
    RepeatCycle,
    LikeCurrentToggle,
    SeekPreview(Option<f32>),
    SeekCommit(f32),
    VolumeChanged(f32),
    VolumeMuteToggle,
    // Lists
    PlayFromList(ListId, usize),
    PlayAll(ListId, bool),
    LikeToggleTrackByIndex(usize, ListId),
    AddToQueue(usize, ListId),
    AddTrackToPlaylist(usize, ListId),
    // Search / online
    SearchChanged(String),
    SearchSubmit,
    SearchOnlineSubmit,
    OnlineSearchFinished(u64, Result<Vec<OnlineTrack>, String>),
    PlayOnline(usize),
    AddOnline(usize),
    OnlineResolved { webpage: String, result: Result<PathBuf, String> },
    // DSP
    EqGainSet(usize, f32),
    EqPreampSet(f32),
    EqBassSet(f32),
    EqEnabledSet(bool),
    ReplayGainSet(bool),
    EqPreset(String),
    EqReset,
    CrossfadeSet(f32),
    GaplessSet(bool),
    // Queue
    QueueRemoveAt(usize),
    QueueMoveUp(usize),
    QueueMoveDown(usize),
    QueueClear,
    QueueDragStart(usize),
    // Lyrics
    LyricsRefetch,
    LyricsFetched { track_id: String, source: String, result: Result<Vec<LyricLine>, String> },
    // Settings
    MonochromeSet(bool),
    DiscordEnabledSet(bool),
    DiscordIdInput(String),
    DiscordIdApply,
    MediaKeysSet(bool),
    ProviderSet(String),
    FolderInputChanged(String),
    FolderAdd,
    FolderRemove(usize),
    RescanLibrary,
    ScanFinished(Result<Vec<Track>, String>),
    ClearStreamCache,
    // Playlists
    PlaylistNew,
    PlaylistDelete(String),
    // Command palette
    PaletteOpen,
    PaletteClose,
    PaletteQueryChanged(String),
    PaletteMove(i32),
    PaletteSelect(usize),
    PaletteConfirm,
    // Async artwork
    CoverReady { track_id: String, avg: Option<[f32; 3]> },
    YtDlpChecked(bool),
    // Global events / tick
    Tick(Instant),
    RawEvent(Event),
}

// ---------------------------------------------------------------------------
// Persisted settings
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedSettings {
    folders: Vec<PathBuf>,
    eq: EqParams,
    volume: f32,
    crossfade_secs: f32,
    gapless: bool,
    monochrome: bool,
    discord_enabled: bool,
    discord_app_id: String,
    media_keys_enabled: bool,
    provider: String,
    shuffle: bool,
    repeat: String,
    right_panel: String,
}

impl Default for PersistedSettings {
    fn default() -> Self {
        PersistedSettings {
            folders: Vec::new(),
            eq: EqParams::default(),
            volume: 0.85,
            crossfade_secs: 0.0,
            gapless: true,
            monochrome: false,
            discord_enabled: false,
            discord_app_id: String::new(),
            media_keys_enabled: true,
            provider: "yt-dlp".to_string(),
            shuffle: false,
            repeat: "off".to_string(),
            right_panel: "hidden".to_string(),
        }
    }
}

// ---------------------------------------------------------------------------
// App state
// ---------------------------------------------------------------------------

pub struct Aether {
    // Paths / persistence
    data_dir: PathBuf,
    pub cache_dir: PathBuf,
    covers_dir: PathBuf,
    streams_dir: PathBuf,
    settings_path: PathBuf,
    db: Arc<Mutex<LibraryDb>>,
    // Library data
    pub tracks: Vec<Track>,
    pub albums: Vec<AlbumGroup>,
    pub artists: Vec<String>,
    pub recent_albums: Vec<usize>,
    pub top_artists: Vec<String>,
    pub playlists: Vec<Playlist>,
    list_cache: HashMap<ListId, Vec<usize>>,
    cover_cache: HashMap<PathBuf, ImageHandle>,
    searcher: LibrarySearch,
    // View state
    pub view: ViewKind,
    pub sidebar_collapsed: bool,
    pub right_panel: PanelKind,
    pub list_offset_rows: f32,
    pub selected_row: usize,
    pub window_width: f32,
    pub window_height: f32,
    window_id: Option<window::Id>,
    maximized: bool,
    pub mini: bool,
    saved_size: Size,
    last_title_press: Option<Instant>,
    // Playback
    engine: Option<AudioEngine>,
    pub engine_sample_rate: u32,
    pub queue: Vec<Track>,
    pub current_idx: Option<usize>,
    pub is_playing: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub volume: f32,
    pub muted: bool,
    pub seek_preview: Option<f32>,
    last_manual_load: Option<(PathBuf, Instant)>,
    // DSP
    pub eq: EqParams,
    pub crossfade_secs: f32,
    pub gapless: bool,
    // Search / online
    pub search_query: String,
    pub online_results: Vec<OnlineTrack>,
    pub online_searching: bool,
    pub online_error: Option<String>,
    pub online_search_started: Option<Instant>,
    pub online_search_gen: u64,
    // Queue interactions
    pub queue_drag: Option<QueueDrag>,
    // Lyrics
    pub lyrics: Vec<LyricLine>,
    pub lyrics_source: String,
    pub lyrics_loading: bool,
    last_lyric_line: usize,
    lyrics_cache: HashMap<String, (String, Vec<LyricLine>)>,
    // Artwork / accent
    cover_avg: Option<[f32; 3]>,
    // Spectrum snapshot for the UI (decayed locally while paused)
    pub spectrum: Arc<Vec<f32>>,
    // Settings (live mirrors of PersistedSettings)
    pub folders: Vec<PathBuf>,
    pub monochrome: bool,
    pub discord_enabled: bool,
    pub discord_connected: bool,
    pub discord_id_input: String,
    pub media_keys_enabled: bool,
    media_keys: Option<MediaKeys>,
    media_keys_failed: bool,
    discord: Option<DiscordRpc>,
    pub provider: String,
    pub folder_input: String,
    pub scanning: bool,
    pub scan_message: String,
    pub cache_size_bytes: u64,
    pub yt_dlp_available: bool,
    settings_dirty: bool,
    last_settings_change: Instant,
    // Shell
    pub toasts: Vec<Toast>,
    toast_seq: u64,
    text_focused: bool,
    // Command palette
    palette_open: bool,
    palette_query: String,
    palette_selected: usize,
}

pub fn run(cfg: Config) -> iced::Result {
    iced::application("AETHER", Aether::update, Aether::view)
        .window(window::Settings {
            size: Size::new(1380.0, 860.0),
            min_size: Some(Size::new(720.0, 480.0)),
            decorations: false,
            ..Default::default()
        })
        .theme(|_| Theme::Dark)
        .subscription(Aether::subscription)
        .antialiasing(true)
        .run_with(move || Aether::boot(cfg))
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl Aether {
    fn boot(cfg: Config) -> (Aether, Task<Message>) {
        let data_dir = cfg.data_dir.clone();
        let _ = std::fs::create_dir_all(&data_dir);
        let cache_dir = dirs::cache_dir()
            .map(|d| d.join("aether"))
            .unwrap_or_else(|| data_dir.join("cache"));
        let covers_dir = cache_dir.join("covers");
        let streams_dir = cache_dir.join("streams");
        let _ = std::fs::create_dir_all(&covers_dir);
        let _ = std::fs::create_dir_all(&streams_dir);
        let settings_path = data_dir.join("settings.json");

        let mut persisted = load_settings(&settings_path);
        if persisted.folders.is_empty() {
            persisted.folders = cfg.library_dirs.clone();
        }
        if persisted.folders.is_empty() {
            if let Some(music) = dirs::audio_dir() {
                if music.is_dir() {
                    persisted.folders.push(music);
                }
            }
        }

        let mut pending_toasts: Vec<(String, ToastKind)> = Vec::new();
        let db_path = data_dir.join("library.db");
        let db = match LibraryDb::open(&db_path) {
            Ok(d) => d,
            Err(e) => {
                pending_toasts.push((format!("{e} — using an in-memory library for this session"), ToastKind::Error));
                match LibraryDb::open(Path::new(":memory:")) {
                    Ok(d) => d,
                    Err(e2) => {
                        // Without a database the app cannot function; this is
                        // the one genuinely fatal startup condition.
                        eprintln!("aether: fatal: cannot open library database: {e2}");
                        std::process::exit(1);
                    }
                }
            }
        };
        let db_arc = Arc::new(Mutex::new(db));
        let tracks = {
            let guard = db_arc.lock();
            match guard {
                Ok(g) => g.all_tracks().unwrap_or_default(),
                Err(poisoned) => poisoned.into_inner().all_tracks().unwrap_or_default(),
            }
        };

        // Audio engine (created lazily again on demand if the device is busy).
        let (mut engine, engine_rate) = match AudioEngine::new() {
            Ok(e) => {
                let rate = e.sample_rate;
                e.set_eq(persisted.eq.clone());
                e.set_volume(persisted.volume);
                e.set_crossfade_ms((persisted.crossfade_secs * 1000.0) as u32);
                e.set_gapless(persisted.gapless);
                (Some(e), rate)
            }
            Err(e) => {
                pending_toasts.push((format!("Audio unavailable: {e}"), ToastKind::Error));
                (None, 0)
            }
        };

        let media_keys = if persisted.media_keys_enabled && !cfg!(target_os = "windows") {
            match MediaKeys::new(None) {
                Ok(mk) => Some(mk),
                Err(e) => {
                    pending_toasts.push((e, ToastKind::Error));
                    None
                }
            }
        } else {
            None
        };

        let discord = if persisted.discord_enabled && !persisted.discord_app_id.trim().is_empty() {
            Some(DiscordRpc::new(persisted.discord_app_id.clone()))
        } else {
            None
        };

        let cache_size_bytes = streaming::cache_size_bytes(&streams_dir);
        let repeat = match persisted.repeat.as_str() {
            "all" => RepeatMode::All,
            "one" => RepeatMode::One,
            _ => RepeatMode::Off,
        };
        let right_panel = match persisted.right_panel.as_str() {
            "queue" => PanelKind::Queue,
            "lyrics" => PanelKind::Lyrics,
            _ => PanelKind::Hidden,
        };

        let mut app = Aether {
            data_dir: data_dir.clone(),
            cache_dir: cache_dir.clone(),
            covers_dir,
            streams_dir,
            settings_path,
            db: db_arc,
            tracks,
            albums: Vec::new(),
            artists: Vec::new(),
            recent_albums: Vec::new(),
            top_artists: Vec::new(),
            playlists: Vec::new(),
            list_cache: HashMap::new(),
            cover_cache: HashMap::new(),
            searcher: LibrarySearch::default(),
            view: ViewKind::Home,
            sidebar_collapsed: false,
            right_panel,
            list_offset_rows: 0.0,
            selected_row: 0,
            window_width: 1380.0,
            window_height: 860.0,
            window_id: None,
            maximized: false,
            mini: false,
            saved_size: Size::new(1380.0, 860.0),
            last_title_press: None,
            engine: engine.take(),
            engine_sample_rate: engine_rate,
            queue: Vec::new(),
            current_idx: None,
            is_playing: false,
            position_secs: 0.0,
            duration_secs: 0.0,
            shuffle: persisted.shuffle,
            repeat,
            volume: persisted.volume,
            muted: false,
            seek_preview: None,
            last_manual_load: None,
            eq: persisted.eq.clone(),
            crossfade_secs: persisted.crossfade_secs,
            gapless: persisted.gapless,
            search_query: String::new(),
            online_results: Vec::new(),
            online_searching: false,
            online_error: None,
            online_search_started: None,
            online_search_gen: 0,
            queue_drag: None,
            lyrics: Vec::new(),
            lyrics_source: String::new(),
            lyrics_loading: false,
            last_lyric_line: 0,
            lyrics_cache: HashMap::new(),
            cover_avg: None,
            spectrum: Arc::new(Vec::new()),
            folders: persisted.folders.clone(),
            monochrome: persisted.monochrome,
            discord_enabled: persisted.discord_enabled,
            discord_connected: false,
            discord_id_input: persisted.discord_app_id.clone(),
            media_keys_enabled: persisted.media_keys_enabled,
            media_keys,
            media_keys_failed: false,
            discord,
            provider: persisted.provider.clone(),
            folder_input: String::new(),
            scanning: false,
            scan_message: String::new(),
            cache_size_bytes,
            yt_dlp_available: false,
            settings_dirty: false,
            last_settings_change: Instant::now(),
            toasts: Vec::new(),
            toast_seq: 0,
            text_focused: false,
            palette_open: false,
            palette_query: String::new(),
            palette_selected: 0,
        };
        app.playlists = app.with_db(|db| db.list_playlists()).unwrap_or_default();
        app.rebuild_derived();
        app.refresh_lists();
        for (text, kind) in pending_toasts {
            app.toast(text, kind);
        }

        let scan_task = if !app.folders.is_empty() {
            app.scanning = true;
            app.scan_message = "Scanning library…".to_string();
            app.start_scan_task()
        } else {
            Task::none()
        };
        let yt_task = Task::perform(
            async {
                tokio::task::spawn_blocking(streaming::yt_dlp_available)
                    .await
                    .unwrap_or(false)
            },
            Message::YtDlpChecked,
        );
        (app, Task::batch(vec![scan_task, yt_task]))
    }

    // -- small helpers --------------------------------------------------------

    pub fn palette(&self) -> Palette {
        Palette::from_cover(self.cover_avg, self.monochrome)
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.current_idx.and_then(|i| self.queue.get(i))
    }

    pub fn cached_list(&self, id: &ListId) -> &[usize] {
        self.list_cache.get(id).map(|v| v.as_slice()).unwrap_or(&[])
    }

    pub fn provider_label(&self) -> &'static str {
        if self.provider == "piped" { "Piped" } else { "yt-dlp" }
    }

    fn with_db<R>(&self, f: impl FnOnce(&mut LibraryDb) -> Result<R, String>) -> Result<R, String> {
        match self.db.lock() {
            Ok(mut g) => f(&mut g),
            Err(poisoned) => f(&mut poisoned.into_inner()),
        }
    }

    fn toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        self.toast_seq += 1;
        let id = self.toast_seq;
        self.toasts.push(Toast {
            id,
            text: text.into(),
            kind,
            created: Instant::now(),
        });
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    fn toast_error(&mut self, text: impl Into<String>) {
        self.toast(text, ToastKind::Error);
    }

    fn mark_settings_dirty(&mut self) {
        self.settings_dirty = true;
        self.last_settings_change = Instant::now();
    }

    fn save_settings_now(&mut self) {
        let dto = self.settings_dto();
        if let Ok(json) = serde_json::to_string_pretty(&dto) {
            let _ = std::fs::write(&self.settings_path, json);
        }
        self.settings_dirty = false;
    }

    fn settings_dto(&self) -> PersistedSettings {
        PersistedSettings {
            folders: self.folders.clone(),
            eq: self.eq.clone(),
            volume: self.volume,
            crossfade_secs: self.crossfade_secs,
            gapless: self.gapless,
            monochrome: self.monochrome,
            discord_enabled: self.discord_enabled,
            discord_app_id: self.discord_id_input.clone(),
            media_keys_enabled: self.media_keys_enabled,
            provider: self.provider.clone(),
            shuffle: self.shuffle,
            repeat: match self.repeat {
                RepeatMode::Off => "off".to_string(),
                RepeatMode::All => "all".to_string(),
                RepeatMode::One => "one".to_string(),
            },
            right_panel: match self.right_panel {
                PanelKind::Hidden => "hidden".to_string(),
                PanelKind::Queue => "queue".to_string(),
                PanelKind::Lyrics => "lyrics".to_string(),
            },
        }
    }

    fn rebuild_derived(&mut self) {
        // Albums
        let mut albums: Vec<AlbumGroup> = Vec::new();
        let mut by_key: HashMap<String, usize> = HashMap::new();
        for (i, t) in self.tracks.iter().enumerate() {
            let artist_key = if !t.album_artist.trim().is_empty() {
                t.album_artist.trim()
            } else {
                t.display_artist()
            };
            let key = format!("{}|{}", artist_key.to_ascii_lowercase(), t.album.to_ascii_lowercase());
            match by_key.get(&key) {
                Some(&pos) => {
                    if let Some(g) = albums.get_mut(pos) {
                        g.track_indices.push(i);
                        if g.cover_path.is_none() {
                            g.cover_path = t.cover_path.clone();
                        }
                        if g.year == 0 && t.year > 0 {
                            g.year = t.year;
                        }
                    }
                }
                None => {
                    by_key.insert(key.clone(), albums.len());
                    albums.push(AlbumGroup {
                        key,
                        title: t.album.clone(),
                        artist: artist_key.to_string(),
                        cover_path: t.cover_path.clone(),
                        year: t.year,
                        track_indices: vec![i],
                    });
                }
            }
        }
        for g in albums.iter_mut() {
            g.track_indices.sort_by_key(|&i| {
                self.tracks
                    .get(i)
                    .map(|t| (t.track_no, t.title.to_ascii_lowercase()))
                    .unwrap_or((0, String::new()))
            });
        }
        albums.sort_by(|a, b| {
            a.artist
                .to_ascii_lowercase()
                .cmp(&b.artist.to_ascii_lowercase())
                .then_with(|| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()))
        });
        self.albums = albums;

        // Artists
        let mut names: std::collections::HashSet<String> = std::collections::HashSet::new();
        for t in &self.tracks {
            names.insert(t.display_artist().to_string());
            if !t.album_artist.trim().is_empty() {
                names.insert(t.album_artist.trim().to_string());
            }
        }
        let mut artists: Vec<String> = names.into_iter().collect();
        artists.sort_by_key(|s| s.to_ascii_lowercase());
        self.artists = artists;

        // Top artists by total plays.
        let mut plays: HashMap<String, u64> = HashMap::new();
        for t in &self.tracks {
            *plays.entry(t.display_artist().to_string()).or_insert(0) += t.play_count;
        }
        let mut top: Vec<(u64, String)> = plays.into_iter().map(|(n, c)| (c, n)).collect();
        top.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        self.top_artists = top.into_iter().take(12).map(|(_, n)| n).collect();

        self.rebuild_recent_albums();
    }

    fn rebuild_recent_albums(&mut self) {
        let mut played: Vec<usize> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.last_played_ms > 0)
            .map(|(i, _)| i)
            .collect();
        played.sort_by_key(|&i| {
            std::cmp::Reverse(self.tracks.get(i).map(|t| t.last_played_ms).unwrap_or(0))
        });
        let mut out: Vec<usize> = Vec::new();
        for ti in played {
            let Some(t) = self.tracks.get(ti) else { continue };
            let artist_key = if !t.album_artist.trim().is_empty() {
                t.album_artist.trim()
            } else {
                t.display_artist()
            };
            let key = format!("{}|{}", artist_key.to_ascii_lowercase(), t.album.to_ascii_lowercase());
            if let Some(pos) = self.albums.iter().position(|a| a.key == key) {
                if !out.contains(&pos) {
                    out.push(pos);
                }
            }
            if out.len() >= 8 {
                break;
            }
        }
        self.recent_albums = out;
    }

    fn refresh_lists(&mut self) {
        let mut cache: HashMap<ListId, Vec<usize>> = HashMap::new();
        cache.insert(ListId::All, (0..self.tracks.len()).collect());
        cache.insert(ListId::Library, (0..self.tracks.len()).collect());
        cache.insert(
            ListId::Liked,
            self.tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| t.favorite)
                .map(|(i, _)| i)
                .collect(),
        );
        let mut recent: Vec<usize> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.last_played_ms > 0)
            .map(|(i, _)| i)
            .collect();
        recent.sort_by_key(|&i| std::cmp::Reverse(self.tracks.get(i).map(|t| t.last_played_ms).unwrap_or(0)));
        cache.insert(ListId::Recent, recent);
        for album in &self.albums {
            cache.insert(ListId::Album(album.key.clone()), album.track_indices.clone());
        }
        for name in &self.artists {
            let idx: Vec<usize> = self
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    t.display_artist() == name.as_str()
                        || (!t.album_artist.trim().is_empty() && t.album_artist.trim() == name.as_str())
                })
                .map(|(i, _)| i)
                .collect();
            cache.insert(ListId::Artist(name.clone()), idx);
        }
        let id_to_idx: HashMap<String, usize> = self
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (t.id.clone(), i))
            .collect();
        for pl in &self.playlists {
            let idx: Vec<usize> = pl
                .track_ids
                .iter()
                .filter_map(|id| id_to_idx.get(id).copied())
                .collect();
            cache.insert(ListId::Playlist(pl.id.clone()), idx);
        }
        self.refresh_search_list(&mut cache);
        self.list_cache = cache;
        self.populate_cover_cache();
    }

    fn refresh_search_list(&self, cache: &mut HashMap<ListId, Vec<usize>>) {
        let idx = if self.search_query.trim().is_empty() {
            (0..self.tracks.len()).collect()
        } else {
            self.searcher.search(&self.tracks, &self.search_query, usize::MAX)
        };
        cache.insert(ListId::Search, idx);
    }

    fn populate_cover_cache(&mut self) {
        for t in &self.tracks {
            if let Some(p) = &t.cover_path {
                self.cover_cache
                    .entry(p.clone())
                    .or_insert_with(|| ImageHandle::from_path(p.clone()));
            }
        }
    }

    pub fn cover_handle_for(&self, track: &Track) -> Option<ImageHandle> {
        track.cover_path.as_ref().and_then(|p| self.cover_handle_for_path(p))
    }

    pub fn cover_handle_for_path(&self, path: &Path) -> Option<ImageHandle> {
        self.cover_cache.get(path).cloned()
    }

    fn current_list_id(&self) -> ListId {
        match &self.view {
            ViewKind::Liked => ListId::Liked,
            ViewKind::Library => ListId::Library,
            ViewKind::Search => ListId::Search,
            ViewKind::Album(k) => ListId::Album(k.clone()),
            ViewKind::Artist(n) => ListId::Artist(n.clone()),
            ViewKind::Playlist(id) => ListId::Playlist(id.clone()),
            ViewKind::Home | ViewKind::Equalizer | ViewKind::Settings => ListId::All,
        }
    }

    // -- engine plumbing -------------------------------------------------------

    fn ensure_engine(&mut self) -> bool {
        if self.engine.is_some() {
            return true;
        }
        match AudioEngine::new() {
            Ok(e) => {
                e.set_eq(self.eq.clone());
                e.set_volume(self.volume);
                e.set_muted(self.muted);
                e.set_crossfade_ms((self.crossfade_secs * 1000.0) as u32);
                e.set_gapless(self.gapless);
                self.engine_sample_rate = e.sample_rate;
                self.engine = Some(e);
                true
            }
            Err(msg) => {
                self.toast_error(format!("Audio unavailable: {msg}"));
                false
            }
        }
    }

    fn compute_next_pos(&self, manual: bool) -> Option<usize> {
        let cur = self.current_idx?;
        if self.queue.is_empty() {
            return None;
        }
        if self.shuffle && self.queue.len() > 1 {
            let mut seed = now_ms() as u64 ^ (cur as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            // splitmix64 step
            seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = seed;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let pick = ((z ^ (z >> 31)) % self.queue.len() as u64) as usize;
            return Some(if pick == cur { (cur + 1) % self.queue.len() } else { pick });
        }
        if cur + 1 < self.queue.len() {
            Some(cur + 1)
        } else if self.repeat == RepeatMode::All || manual {
            if self.queue.len() > 1 || manual {
                Some(0)
            } else {
                None
            }
        } else {
            None
        }
    }

    fn refresh_engine_next(&self) {
        let Some(engine) = &self.engine else { return };
        if self.repeat == RepeatMode::One {
            engine.set_next(None, 0.0);
            return;
        }
        let next_path = self
            .compute_next_pos(false)
            .and_then(|pos| self.queue.get(pos))
            .and_then(|t| t.playback_path().cloned());
        let rg = self
            .compute_next_pos(false)
            .and_then(|pos| self.queue.get(pos))
            .and_then(|t| t.replay_gain_db)
            .unwrap_or(0.0);
        engine.set_next(next_path, rg);
    }

    /// Start playback of `queue[current_idx]`. Returns an async task when the
    /// track first needs to be downloaded (online sources).
    fn start_playback_at_current(&mut self) -> Task<Message> {
        let Some(idx) = self.current_idx else { return Task::none() };
        let Some(track) = self.queue.get(idx).cloned() else { return Task::none() };
        self.position_secs = 0.0;
        self.seek_preview = None;
        self.last_lyric_line = 0;

        if track.source.is_remote() && track.playback_path().is_none() {
            // Resolve + download off-thread, then OnlineResolved starts it.
            let webpage = track.source.webpage().unwrap_or("").to_string();
            let online = OnlineTrack {
                title: track.title.clone(),
                artist: track.artist.clone(),
                webpage_url: webpage.clone(),
                stream_url: None,
                duration_secs: track.duration_secs,
                thumbnail: None,
            };
            let streams_dir = self.streams_dir.clone();
            let prefer_direct = self.provider == "piped";
            return Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || {
                        streaming::ensure_cached(&online, &streams_dir, prefer_direct)
                    })
                    .await
                    .map_err(|e| format!("stream download task failed: {e}"))?
                },
                move |result| Message::OnlineResolved { webpage: webpage.clone(), result },
            );
        }
        self.play_local_track(&track)
    }

    fn play_local_track(&mut self, track: &Track) -> Task<Message> {
        if !self.ensure_engine() {
            return Task::none();
        }
        let Some(path) = track.playback_path().cloned() else {
            self.toast_error("This track has no playable source.");
            return Task::none();
        };
        self.last_manual_load = Some((path.clone(), Instant::now()));
        if let Some(engine) = &self.engine {
            engine.load(path, track.replay_gain_db.unwrap_or(0.0), true);
        }
        self.is_playing = true;
        self.duration_secs = track.duration_secs;
        let task = self.on_track_started(track);
        self.refresh_engine_next();
        task
    }

    /// Side effects whenever a track becomes the audible one: cover accent,
    /// lyrics, Discord/MPRIS metadata, play-count bookkeeping.
    fn on_track_started(&mut self, track: &Track) -> Task<Message> {
        let track = track.clone();
        // Play count + recency.
        let _ = self.with_db(|db| db.record_play(&track.id, now_ms()));
        if let Some(local) = self.tracks.iter_mut().find(|t| t.id == track.id) {
            local.play_count += 1;
            local.last_played_ms = now_ms();
        }
        self.rebuild_recent_albums();

        // Cover accent (async decode, never on the UI thread).
        let cover_task = match &track.cover_path {
            Some(p) => {
                let p = p.clone();
                let tid = track.id.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || -> Option<[f32; 3]> {
                            let bytes = std::fs::read(&p).ok()?;
                            crate::ui::theme::average_color(&bytes)
                        })
                        .await
                        .ok()
                        .flatten()
                    },
                    move |avg| Message::CoverReady { track_id: tid.clone(), avg },
                )
            }
            None => {
                self.cover_avg = None;
                Task::none()
            }
        };

        // Lyrics: local .lrc synchronously, cache, else LRCLIB fetch task.
        self.lyrics.clear();
        self.lyrics_source.clear();
        self.lyrics_loading = false;
        self.last_lyric_line = 0;
        let lyrics_task = self.load_lyrics_task(&track);

        // OS integrations.
        let started_ms = now_ms() - (self.position_secs * 1000.0) as i64;
        let ends_ms = if track.duration_secs > 0.0 {
            Some(started_ms + (track.duration_secs * 1000.0) as i64)
        } else {
            None
        };
        if let Some(discord) = &self.discord {
            discord.set_track(&track.title, &track.display_artist(), &track.album, started_ms, ends_ms);
        }
        if let Some(mk) = &mut self.media_keys {
            let cover_url = track
                .cover_path
                .as_ref()
                .map(|p| format!("file://{}", p.display()));
            mk.set_track(
                &track.title,
                track.display_artist(),
                &track.album,
                cover_url,
                Duration::from_secs_f64(track.duration_secs.max(0.0)),
            );
            mk.set_playback(true, Duration::ZERO);
        }

        Task::batch(vec![cover_task, lyrics_task])
    }

    fn load_lyrics_task(&mut self, track: &Track) -> Task<Message> {
        if let Some(path) = track.playback_path() {
            if let Some(lines) = lyrics::load_local_lrc(path) {
                self.lyrics = lines;
                self.lyrics_source = "Local .lrc file".to_string();
                return Task::none();
            }
        }
        if let Some((source, lines)) = self.lyrics_cache.get(&track.id).cloned() {
            self.lyrics = lines;
            self.lyrics_source = source;
            return Task::none();
        }
        let title = track.title.clone();
        let artist = track.display_artist().to_string();
        let album = track.album.clone();
        let dur = track.duration_secs;
        let tid = track.id.clone();
        self.lyrics_loading = true;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    lyrics::fetch_lrclib(&title, &artist, &album, dur)
                })
                .await
                .map_err(|e| format!("lyrics task failed: {e}"))?
            },
            move |result| Message::LyricsFetched {
                track_id: tid.clone(),
                source: "LRCLIB".to_string(),
                result,
            },
        )
    }

    fn start_online_search(&mut self) -> Task<Message> {
        let query = self.search_query.trim().to_string();
        if query.is_empty() {
            self.toast_error("Type a search query first.");
            return Task::none();
        }
        // A new search supersedes any in-flight one: bump the generation so
        // a late/never-arriving result from the previous request is ignored
        // instead of wedging the UI on "Searching...".
        self.online_search_gen += 1;
        let gen = self.online_search_gen;
        self.online_searching = true;
        self.online_search_started = Some(Instant::now());
        self.online_error = None;
        self.online_results.clear();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || streaming::search_online(&query))
                    .await
                    .map_err(|e| format!("online search task failed: {e}"))?
            },
            move |result| Message::OnlineSearchFinished(gen, result),
        )
    }

    fn handle_ended(&mut self) -> Task<Message> {
        if self.repeat == RepeatMode::One {
            if let Some(engine) = &self.engine {
                engine.seek(0.0);
                engine.play();
            }
            self.is_playing = true;
            self.duration_secs = self.current_track().map(|t| t.duration_secs).unwrap_or(0.0);
            return Task::none();
        }
        match self.compute_next_pos(false) {
            Some(pos) => {
                self.current_idx = Some(pos);
                self.start_playback_at_current()
            }
            None => {
                self.is_playing = false;
                if let Some(mk) = &mut self.media_keys {
                    mk.set_playback(false, Duration::ZERO);
                }
                Task::none()
            }
        }
    }

    fn seek_by(&mut self, delta_secs: f64) {
        let target = (self.position_secs + delta_secs).clamp(0.0, self.duration_secs.max(0.0));
        if let Some(engine) = &self.engine {
            engine.seek(target);
        }
        self.position_secs = target;
        if let Some(mk) = &mut self.media_keys {
            mk.set_playback(self.is_playing, Duration::from_secs_f64(target.max(0.0)));
        }
    }

    fn toggle_play_inner(&mut self) -> Task<Message> {
        if self.current_idx.is_none() {
            if !self.tracks.is_empty() {
                return self.play_from_list_inner(&ListId::All, 0);
            }
            return Task::none();
        }
        if !self.ensure_engine() {
            return Task::none();
        }
        let has_source = self
            .engine
            .as_ref()
            .map(|e| e.shared().has_source.load(std::sync::atomic::Ordering::Relaxed))
            .unwrap_or(false);
        if !has_source {
            return self.start_playback_at_current();
        }
        let now_playing = !self.is_playing;
        if let Some(engine) = &self.engine {
            if now_playing {
                engine.play();
            } else {
                engine.pause();
            }
        }
        self.is_playing = now_playing;
        if let Some(mk) = &mut self.media_keys {
            mk.set_playback(now_playing, Duration::from_secs_f64(self.position_secs.max(0.0)));
        }
        // Keep Discord timestamps honest across pause/resume.
        if let Some(track) = self.current_track().cloned() {
            if let Some(discord) = &self.discord {
                if now_playing {
                    let started = now_ms() - (self.position_secs * 1000.0) as i64;
                    let ends = if track.duration_secs > 0.0 {
                        Some(started + (track.duration_secs * 1000.0) as i64)
                    } else {
                        None
                    };
                    discord.set_track(&track.title, track.display_artist(), &track.album, started, ends);
                } else {
                    discord.clear();
                }
            }
        }
        Task::none()
    }

    fn play_from_list_inner(&mut self, list_id: &ListId, pos: usize) -> Task<Message> {
        let indices = self.cached_list(list_id).to_vec();
        if indices.is_empty() || pos >= indices.len() {
            return Task::none();
        }
        let mut new_queue: Vec<Track> = Vec::with_capacity(indices.len());
        for &i in &indices {
            if let Some(t) = self.tracks.get(i) {
                new_queue.push(t.clone());
            }
        }
        if pos >= new_queue.len() {
            return Task::none();
        }
        self.queue = new_queue;
        self.current_idx = Some(pos);
        self.selected_row = pos;
        self.start_playback_at_current()
    }

    fn play_all_inner(&mut self, list_id: &ListId, shuffle: bool) -> Task<Message> {
        let len = self.cached_list(list_id).len();
        if len == 0 {
            return Task::none();
        }
        if shuffle {
            let seed = now_ms() as u64;
            let pos = (seed % len as u64) as usize;
            self.shuffle = true;
            self.mark_settings_dirty();
            self.play_from_list_inner(list_id, pos)
        } else {
            self.play_from_list_inner(list_id, 0)
        }
    }

    fn play_queue_at(&mut self, pos: usize) -> Task<Message> {
        if pos >= self.queue.len() {
            return Task::none();
        }
        self.current_idx = Some(pos);
        self.start_playback_at_current()
    }

    fn next_manual(&mut self) -> Task<Message> {
        match self.compute_next_pos(true) {
            Some(pos) => self.play_queue_at(pos),
            None => Task::none(),
        }
    }

    fn prev_track(&mut self) -> Task<Message> {
        if self.position_secs > 3.0 {
            self.seek_by(-self.position_secs);
            return Task::none();
        }
        let Some(cur) = self.current_idx else { return Task::none() };
        if self.queue.is_empty() {
            return Task::none();
        }
        let target = if cur == 0 {
            if self.repeat == RepeatMode::All { self.queue.len() - 1 } else { 0 }
        } else {
            cur - 1
        };
        self.play_queue_at(target)
    }

    fn toggle_like_track(&mut self, track_id: &str) {
        let new_value = match self.tracks.iter_mut().find(|t| t.id == track_id) {
            Some(t) => {
                t.favorite = !t.favorite;
                t.favorite
            }
            None => return,
        };
        if let Err(e) = self.with_db(|db| db.set_favorite(track_id, new_value)) {
            self.toast_error(e);
            return;
        }
        for q in self.queue.iter_mut() {
            if q.id == track_id {
                q.favorite = new_value;
            }
        }
        self.refresh_lists();
    }

    fn start_scan_task(&self) -> Task<Message> {
        let folders = self.folders.clone();
        let covers = self.covers_dir.clone();
        let db = Arc::clone(&self.db);
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || -> Result<Vec<Track>, String> {
                    let result = scanner::scan_folders(&folders, &covers)?;
                    let mut guard = match db.lock() {
                        Ok(g) => g,
                        Err(poisoned) => poisoned.into_inner(),
                    };
                    let _ = guard.upsert_tracks(&result.tracks);
                    let ids: Vec<String> = result.tracks.iter().map(|t| t.id.clone()).collect();
                    let _ = guard.delete_missing_local(&ids);
                    guard.all_tracks()
                })
                .await
                .map_err(|e| format!("scan task failed: {e}"))?
            },
            Message::ScanFinished,
        )
    }

    // -- update -----------------------------------------------------------------

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick(_) => self.on_tick(),
            Message::RawEvent(event) => self.on_raw_event(event),
            Message::WindowEvent(id, event) => {
                self.window_id = Some(id);
                if let window::Event::Resized(size) = event {
                    self.window_width = size.width;
                    self.window_height = size.height;
                    if !self.mini {
                        self.saved_size = size;
                    }
                }
                if matches!(event, window::Event::Opened { .. }) && cfg!(target_os = "windows") {
                    if self.media_keys_enabled && self.media_keys.is_none() && !self.media_keys_failed {
                        return window::get_raw_id::<Message>(id).map(Message::WindowRawId);
                    }
                }
                Task::none()
            }
            Message::WindowRawId(raw) => {
                if self.media_keys_enabled && self.media_keys.is_none() && !self.media_keys_failed {
                    match MediaKeys::new(Some(raw as usize)) {
                        Ok(mk) => {
                            self.media_keys = Some(mk);
                            if let Some(t) = self.current_track().cloned() {
                                if let Some(mk) = &mut self.media_keys {
                                    mk.set_track(
                                        &t.title,
                                        t.display_artist(),
                                        &t.album,
                                        t.cover_path.as_ref().map(|p| format!("file://{}", p.display())),
                                        Duration::from_secs_f64(t.duration_secs.max(0.0)),
                                    );
                                }
                            }
                        }
                        Err(e) => {
                            self.media_keys_failed = true;
                            self.toast_error(e);
                        }
                    }
                }
                Task::none()
            }
            Message::MaximizedSet(v) => {
                self.maximized = v;
                Task::none()
            }
            Message::TitlePress => {
                let now = Instant::now();
                let double = self
                    .last_title_press
                    .map(|t| now.duration_since(t) < Duration::from_millis(400))
                    .unwrap_or(false);
                self.last_title_press = Some(now);
                if double {
                    self.last_title_press = None;
                    self.toggle_maximize_task()
                } else if let Some(id) = self.window_id {
                    window::drag(id)
                } else {
                    Task::none()
                }
            }
            Message::WindowMinimize => match self.window_id {
                Some(id) => window::minimize(id, true),
                None => window::get_latest().and_then(|id| window::minimize(id, true)),
            },
            Message::WindowMaximizeToggle => self.toggle_maximize_task(),
            Message::WindowClose => window::get_latest().and_then(|id| window::close(id)),
            Message::MiniToggle => self.toggle_mini_task(),
            Message::ToggleSidebar => {
                self.sidebar_collapsed = !self.sidebar_collapsed;
                Task::none()
            }
            Message::ToggleRightPanel(panel) => {
                self.right_panel = if self.right_panel == panel {
                    PanelKind::Hidden
                } else {
                    panel
                };
                self.mark_settings_dirty();
                Task::none()
            }
            Message::Navigate(view) => {
                self.view = view;
                self.list_offset_rows = 0.0;
                self.selected_row = 0;
                self.text_focused = false;
                if self.view == ViewKind::Settings {
                    self.cache_size_bytes = streaming::cache_size_bytes(&self.streams_dir);
                }
                if self.view == ViewKind::Search {
                    text_input::focus("search-input")
                } else {
                    Task::none()
                }
            }
            Message::ToastDismiss(id) => {
                self.toasts.retain(|t| t.id != id);
                Task::none()
            }
            // Transport
            Message::TogglePlay => {
                self.text_focused = false;
                self.toggle_play_inner()
            }
            Message::NextTrack => self.next_manual(),
            Message::PrevTrack => self.prev_track(),
            Message::ShuffleToggle => {
                self.shuffle = !self.shuffle;
                self.mark_settings_dirty();
                self.refresh_engine_next();
                Task::none()
            }
            Message::RepeatCycle => {
                self.repeat = match self.repeat {
                    RepeatMode::Off => RepeatMode::All,
                    RepeatMode::All => RepeatMode::One,
                    RepeatMode::One => RepeatMode::Off,
                };
                self.mark_settings_dirty();
                self.refresh_engine_next();
                Task::none()
            }
            Message::LikeCurrentToggle => {
                if let Some(id) = self.current_track().map(|t| t.id.clone()) {
                    self.toggle_like_track(&id);
                }
                Task::none()
            }
            Message::SeekPreview(frac) => {
                self.seek_preview = frac;
                Task::none()
            }
            Message::SeekCommit(frac) => {
                self.seek_preview = None;
                let secs = frac.clamp(0.0, 1.0) as f64 * self.duration_secs.max(0.0);
                if let Some(engine) = &self.engine {
                    engine.seek(secs);
                }
                self.position_secs = secs;
                Task::none()
            }
            Message::VolumeChanged(v) => {
                self.volume = v.clamp(0.0, 1.0) as f32;
                if self.volume > 0.0 {
                    self.muted = false;
                }
                if let Some(engine) = &self.engine {
                    engine.set_volume(self.volume);
                    engine.set_muted(self.muted);
                }
                self.mark_settings_dirty();
                Task::none()
            }
            Message::VolumeMuteToggle => {
                self.muted = !self.muted;
                if !self.muted && self.volume <= 0.0 {
                    self.volume = 0.5;
                }
                if let Some(engine) = &self.engine {
                    engine.set_volume(self.volume);
                    engine.set_muted(self.muted);
                }
                self.mark_settings_dirty();
                Task::none()
            }
            // Lists
            Message::PlayFromList(list_id, pos) => self.play_from_list_inner(&list_id, pos),
            Message::PlayAll(list_id, shuffle) => self.play_all_inner(&list_id, shuffle),
            Message::LikeToggleTrackByIndex(pos, list_id) => {
                if let Some(&idx) = self.cached_list(&list_id).get(pos) {
                    if let Some(t) = self.tracks.get(idx).cloned() {
                        self.toggle_like_track(&t.id);
                    }
                }
                Task::none()
            }
            Message::AddToQueue(pos, list_id) => {
                if let Some(&idx) = self.cached_list(&list_id).get(pos) {
                    if let Some(t) = self.tracks.get(idx).cloned() {
                        self.queue.push(t);
                        self.refresh_engine_next();
                        self.toast("Added to queue", ToastKind::Info);
                    }
                }
                Task::none()
            }
            Message::AddTrackToPlaylist(pos, list_id) => {
                if let Some(&idx) = self.cached_list(&list_id).get(pos) {
                    if let Some(t) = self.tracks.get(idx).cloned() {
                        self.add_track_to_playlist(&t.id);
                    }
                }
                Task::none()
            }
            // Search / online
            Message::SearchChanged(value) => {
                self.search_query = value;
                self.text_focused = true;
                if !self.search_query.trim().is_empty() && self.view != ViewKind::Search {
                    self.view = ViewKind::Search;
                }
                self.list_offset_rows = 0.0;
                self.selected_row = 0;
                let idx = if self.search_query.trim().is_empty() {
                    (0..self.tracks.len()).collect()
                } else {
                    self.searcher.search(&self.tracks, &self.search_query, usize::MAX)
                };
                self.list_cache.insert(ListId::Search, idx);
                Task::none()
            }
            Message::SearchSubmit => {
                self.view = ViewKind::Search;
                self.start_online_search()
            }
            Message::SearchOnlineSubmit => self.start_online_search(),
            Message::OnlineSearchFinished(gen, result) => {
                if gen != self.online_search_gen {
                    // Stale result from a superseded/timed-out search.
                    return Task::none();
                }
                self.online_searching = false;
                self.online_search_started = None;
                match result {
                    Ok(tracks) => {
                        self.online_results = tracks;
                    }
                    Err(e) => {
                        self.online_error = Some(e.clone());
                        self.toast_error(e);
                    }
                }
                Task::none()
            }
            Message::PlayOnline(i) => {
                if let Some(online) = self.online_results.get(i).cloned() {
                    let track = synthetic_online_track(&online);
                    self.enqueue_online(track);
                    if let Some(pos) = self.queue.iter().rposition(|t| t.id == synthetic_id(&online)) {
                        self.current_idx = Some(pos);
                    }
                    self.start_playback_at_current()
                } else {
                    Task::none()
                }
            }
            Message::AddOnline(i) => {
                if let Some(online) = self.online_results.get(i).cloned() {
                    self.enqueue_online(synthetic_online_track(&online));
                    self.refresh_engine_next();
                    self.toast("Added to queue", ToastKind::Info);
                }
                Task::none()
            }
            Message::OnlineResolved { webpage, result } => {
                match result {
                    Ok(path) => {
                        let mut resolved_track: Option<Track> = None;
                        for t in self.queue.iter_mut() {
                            if let TrackSource::Remote { webpage: w, cache_path } = &mut t.source {
                                if *w == webpage {
                                    *cache_path = Some(path.clone());
                                    t.path = path.clone();
                                    resolved_track = Some(t.clone());
                                }
                            }
                        }
                        if let Some(track) = resolved_track {
                            let _ = self.with_db(|db| db.upsert_tracks(std::slice::from_ref(&track)));
                            if !self.tracks.iter().any(|t| t.id == track.id) {
                                self.tracks.push(track.clone());
                                self.refresh_lists();
                            }
                            if self.current_track().map(|t| t.id.as_str()) == Some(track.id.as_str()) {
                                return self.play_local_track(&track);
                            }
                            self.refresh_engine_next();
                        }
                        Task::none()
                    }
                    Err(e) => {
                        self.toast_error(format!("Stream download failed: {e}"));
                        Task::none()
                    }
                }
            }
            // DSP
            Message::EqGainSet(i, v) => {
                if let Some(slot) = self.eq.gains_db.get_mut(i) {
                    *slot = v.clamp(-12.0, 12.0);
                }
                self.apply_eq();
                Task::none()
            }
            Message::EqPreampSet(v) => {
                self.eq.preamp_db = v.clamp(-12.0, 12.0);
                self.apply_eq();
                Task::none()
            }
            Message::EqBassSet(v) => {
                self.eq.bass_boost_db = v.clamp(0.0, 12.0);
                self.apply_eq();
                Task::none()
            }
            Message::EqEnabledSet(on) => {
                self.eq.enabled = on;
                self.apply_eq();
                Task::none()
            }
            Message::ReplayGainSet(on) => {
                self.eq.replay_gain = on;
                self.apply_eq();
                Task::none()
            }
            Message::EqPreset(name) => {
                if let Some(p) = EqParams::preset(&name) {
                    self.eq = p;
                    self.apply_eq();
                    self.toast(format!("EQ preset: {name}"), ToastKind::Success);
                }
                Task::none()
            }
            Message::EqReset => {
                self.eq = EqParams::default();
                self.apply_eq();
                Task::none()
            }
            Message::CrossfadeSet(v) => {
                self.crossfade_secs = v.clamp(0.0, 12.0);
                if let Some(engine) = &self.engine {
                    engine.set_crossfade_ms((self.crossfade_secs * 1000.0) as u32);
                }
                self.mark_settings_dirty();
                Task::none()
            }
            Message::GaplessSet(on) => {
                self.gapless = on;
                if let Some(engine) = &self.engine {
                    engine.set_gapless(on);
                }
                self.refresh_engine_next();
                self.mark_settings_dirty();
                Task::none()
            }
            // Queue
            Message::QueueRemoveAt(i) => {
                if i < self.queue.len() {
                    self.queue.remove(i);
                    match self.current_idx {
                        Some(cur) if cur == i => {
                            self.current_idx = None;
                            self.is_playing = false;
                            if let Some(engine) = &self.engine {
                                engine.stop();
                            }
                        }
                        Some(cur) if cur > i => {
                            self.current_idx = Some(cur - 1);
                        }
                        _ => {}
                    }
                    self.refresh_engine_next();
                }
                Task::none()
            }
            Message::QueueMoveUp(i) => {
                self.move_queue_item(i, i.saturating_sub(1));
                Task::none()
            }
            Message::QueueMoveDown(i) => {
                self.move_queue_item(i, i + 1);
                Task::none()
            }
            Message::QueueClear => {
                self.queue.clear();
                self.current_idx = None;
                self.is_playing = false;
                self.position_secs = 0.0;
                self.duration_secs = 0.0;
                if let Some(engine) = &self.engine {
                    engine.stop();
                    engine.set_next(None, 0.0);
                }
                if let Some(discord) = &self.discord {
                    discord.clear();
                }
                Task::none()
            }
            Message::QueueDragStart(i) => {
                self.queue_drag = Some(QueueDrag { index: i, start_y: None, current_y: None });
                Task::none()
            }
            // Lyrics
            Message::LyricsRefetch => {
                if let Some(track) = self.current_track().cloned() {
                    self.lyrics_cache.remove(&track.id);
                    self.lyrics.clear();
                    self.lyrics_source.clear();
                    self.load_lyrics_task(&track)
                } else {
                    Task::none()
                }
            }
            Message::LyricsFetched { track_id, source, result } => {
                self.lyrics_loading = false;
                let is_current = self.current_track().map(|t| t.id.as_str()) == Some(track_id.as_str());
                match result {
                    Ok(lines) => {
                        self.lyrics_cache.insert(track_id, (source.clone(), lines.clone()));
                        if is_current {
                            self.lyrics = lines;
                            self.lyrics_source = source;
                            self.last_lyric_line = 0;
                        }
                    }
                    Err(e) => {
                        if is_current {
                            self.lyrics_source = e;
                        }
                    }
                }
                Task::none()
            }
            // Settings
            Message::MonochromeSet(on) => {
                self.monochrome = on;
                self.mark_settings_dirty();
                Task::none()
            }
            Message::DiscordEnabledSet(on) => {
                self.discord_enabled = on;
                self.mark_settings_dirty();
                if on {
                    let id = self.discord_id_input.trim().to_string();
                    self.discord = Some(DiscordRpc::new(id));
                    if let Some(t) = self.current_track().cloned() {
                        let started = now_ms() - (self.position_secs * 1000.0) as i64;
                        let ends = if t.duration_secs > 0.0 {
                            Some(started + (t.duration_secs * 1000.0) as i64)
                        } else {
                            None
                        };
                        if let Some(d) = &self.discord {
                            d.set_track(&t.title, t.display_artist(), &t.album, started, ends);
                        }
                    }
                } else {
                    self.discord = None;
                    self.discord_connected = false;
                }
                Task::none()
            }
            Message::DiscordIdInput(value) => {
                self.discord_id_input = value;
                self.text_focused = true;
                self.mark_settings_dirty();
                Task::none()
            }
            Message::DiscordIdApply => {
                self.mark_settings_dirty();
                self.save_settings_now();
                if self.discord_enabled {
                    self.discord = Some(DiscordRpc::new(self.discord_id_input.trim().to_string()));
                }
                self.toast("Discord application ID saved", ToastKind::Success);
                Task::none()
            }
            Message::MediaKeysSet(on) => {
                self.media_keys_enabled = on;
                self.mark_settings_dirty();
                if on {
                    if cfg!(target_os = "windows") {
                        self.media_keys_failed = false;
                        if let Some(id) = self.window_id {
                            return window::get_raw_id::<Message>(id).map(Message::WindowRawId);
                        }
                        self.toast("Media keys will attach once the window is ready.", ToastKind::Info);
                    } else {
                        match MediaKeys::new(None) {
                            Ok(mk) => self.media_keys = Some(mk),
                            Err(e) => self.toast_error(e),
                        }
                    }
                } else {
                    self.media_keys = None;
                }
                Task::none()
            }
            Message::ProviderSet(provider) => {
                self.provider = provider;
                self.mark_settings_dirty();
                Task::none()
            }
            Message::FolderInputChanged(value) => {
                self.folder_input = value;
                self.text_focused = true;
                Task::none()
            }
            Message::FolderAdd => {
                let path = PathBuf::from(self.folder_input.trim().to_string());
                if self.folder_input.trim().is_empty() {
                    self.toast_error("Enter a folder path first.");
                    return Task::none();
                }
                if !path.is_dir() {
                    self.toast_error(format!("Folder does not exist: {}", path.display()));
                    return Task::none();
                }
                if !self.folders.contains(&path) {
                    self.folders.push(path);
                }
                self.folder_input.clear();
                self.mark_settings_dirty();
                self.save_settings_now();
                self.begin_scan()
            }
            Message::FolderRemove(i) => {
                if i < self.folders.len() {
                    let removed = self.folders.remove(i);
                    self.mark_settings_dirty();
                    self.save_settings_now();
                    self.toast(format!("Removed {}", removed.display()), ToastKind::Info);
                    self.begin_scan()
                } else {
                    Task::none()
                }
            }
            Message::RescanLibrary => self.begin_scan(),
            Message::ScanFinished(result) => {
                self.scanning = false;
                match result {
                    Ok(tracks) => {
                        let count = tracks.len();
                        self.tracks = tracks;
                        self.rebuild_derived();
                        self.refresh_lists();
                        self.scan_message = format!("Library updated · {count} tracks");
                        self.toast(format!("Library scanned · {count} tracks"), ToastKind::Success);
                    }
                    Err(e) => {
                        self.scan_message = e.clone();
                        self.toast_error(format!("Scan failed: {e}"));
                    }
                }
                Task::none()
            }
            Message::ClearStreamCache => {
                match streaming::clear_cache(&self.streams_dir) {
                    Ok(()) => {
                        for t in self.queue.iter_mut().chain(self.tracks.iter_mut()) {
                            if let TrackSource::Remote { cache_path, .. } = &mut t.source {
                                *cache_path = None;
                            }
                        }
                        self.cache_size_bytes = 0;
                        self.toast("Stream cache cleared", ToastKind::Success);
                    }
                    Err(e) => self.toast_error(e),
                }
                Task::none()
            }
            // Playlists
            Message::PlaylistNew => {
                self.create_playlist_auto();
                Task::none()
            }
            Message::PlaylistDelete(id) => {
                match self.with_db(|db| db.delete_playlist(&id)) {
                    Ok(()) => {
                        self.playlists.retain(|p| p.id != id);
                        self.refresh_lists();
                        if self.view == ViewKind::Playlist(id) {
                            self.view = ViewKind::Library;
                        }
                        self.toast("Playlist deleted", ToastKind::Info);
                    }
                    Err(e) => self.toast_error(e),
                }
                Task::none()
            }
            // Palette
            Message::PaletteOpen => {
                self.palette_open = true;
                self.palette_query.clear();
                self.palette_selected = 0;
                self.text_focused = true;
                text_input::focus("palette-input")
            }
            Message::PaletteClose => {
                self.palette_open = false;
                self.text_focused = false;
                Task::none()
            }
            Message::PaletteQueryChanged(value) => {
                self.palette_query = value;
                self.palette_selected = 0;
                Task::none()
            }
            Message::PaletteMove(delta) => {
                let len = self.palette_items().len();
                if len > 0 {
                    let cur = self.palette_selected as i32;
                    let next = (cur + delta).clamp(0, len as i32 - 1);
                    self.palette_selected = next as usize;
                }
                Task::none()
            }
            Message::PaletteSelect(i) => self.activate_palette_item(i),
            Message::PaletteConfirm => {
                let i = self.palette_selected;
                self.activate_palette_item(i)
            }
            // Artwork
            Message::YtDlpChecked(found) => {
                self.yt_dlp_available = found;
                Task::none()
            }
            Message::CoverReady { track_id, avg } => {
                if self.current_track().map(|t| t.id.as_str()) == Some(track_id.as_str()) {
                    self.cover_avg = avg;
                }
                Task::none()
            }
        }
    }

    fn apply_eq(&mut self) {
        if let Some(engine) = &self.engine {
            engine.set_eq(self.eq.clone());
        }
        self.mark_settings_dirty();
    }

    fn move_queue_item(&mut self, from: usize, to: usize) {
        if from >= self.queue.len() || to >= self.queue.len() || from == to {
            return;
        }
        let item = self.queue.remove(from);
        self.queue.insert(to, item);
        if let Some(cur) = self.current_idx {
            self.current_idx = Some(if cur == from {
                to
            } else if from < cur && cur <= to {
                cur - 1
            } else if to <= cur && cur < from {
                cur + 1
            } else {
                cur
            });
        }
        self.refresh_engine_next();
    }

    fn add_track_to_playlist(&mut self, track_id: &str) {
        if self.playlists.is_empty() {
            self.create_playlist_auto();
        }
        let Some(pl) = self.playlists.first().cloned() else {
            self.toast_error("Could not create a playlist.");
            return;
        };
        if pl.track_ids.iter().any(|id| id == track_id) {
            self.toast(format!("Already in “{}”", pl.name), ToastKind::Info);
            return;
        }
        let mut ids = pl.track_ids.clone();
        ids.push(track_id.to_string());
        match self.with_db(|db| db.set_playlist_tracks(&pl.id, &ids)) {
            Ok(()) => {
                if let Some(slot) = self.playlists.iter_mut().find(|p| p.id == pl.id) {
                    slot.track_ids = ids;
                }
                self.refresh_lists();
                self.toast(format!("Added to “{}”", pl.name), ToastKind::Success);
            }
            Err(e) => self.toast_error(e),
        }
    }

    fn create_playlist_auto(&mut self) {
        let name = format!("My Playlist {}", self.playlists.len() + 1);
        match self.with_db(|db| db.create_playlist(&name, now_ms())) {
            Ok(pl) => {
                self.playlists.push(pl.clone());
                self.refresh_lists();
                self.view = ViewKind::Playlist(pl.id.clone());
                self.toast(format!("Created “{name}”"), ToastKind::Success);
            }
            Err(e) => self.toast_error(e),
        }
    }

    fn enqueue_online(&mut self, track: Track) {
        if let Some(existing) = self.queue.iter_mut().find(|t| t.id == track.id) {
            *existing = track;
        } else {
            self.queue.push(track);
        }
    }

    fn begin_scan(&mut self) -> Task<Message> {
        if self.scanning {
            return Task::none();
        }
        if self.folders.is_empty() {
            self.toast_error("Add a music folder first.");
            return Task::none();
        }
        self.scanning = true;
        self.scan_message = "Scanning library…".to_string();
        self.start_scan_task()
    }

    fn toggle_maximize_task(&mut self) -> Task<Message> {
        match self.window_id {
            Some(id) => window::toggle_maximize::<()>(id)
                .then(move |_| window::get_maximized(id).map(Message::MaximizedSet)),
            None => window::get_latest().and_then(|id| {
                window::toggle_maximize::<()>(id)
                    .then(move |_| window::get_maximized(id).map(Message::MaximizedSet))
            }),
        }
    }

    fn toggle_mini_task(&mut self) -> Task<Message> {
        self.mini = !self.mini;
        let target = if self.mini {
            Size::new(500.0, 210.0)
        } else {
            self.saved_size
        };
        match self.window_id {
            Some(id) => window::resize(id, target),
            None => window::get_latest().and_then(move |id| window::resize(id, target)),
        }
    }

    // -- palette ---------------------------------------------------------------

    fn palette_items(&self) -> Vec<PaletteItem> {
        let mut items: Vec<PaletteItem> = Vec::new();
        let mut push_action = |label: &str, hint: &str, action: PaletteAction, items: &mut Vec<PaletteItem>| {
            if self.palette_query.trim().is_empty()
                || self.searcher.label_score(label, &self.palette_query).is_some()
            {
                items.push(PaletteItem {
                    label: label.to_string(),
                    hint: hint.to_string(),
                    action,
                });
            }
        };
        push_action("Play / pause", "Space", PaletteAction::TogglePlay, &mut items);
        push_action("Next track", "", PaletteAction::Next, &mut items);
        push_action("Previous track", "", PaletteAction::Prev, &mut items);
        push_action("Toggle shuffle", "", PaletteAction::Shuffle, &mut items);
        push_action("Go to Home", "", PaletteAction::Navigate(ViewKind::Home), &mut items);
        push_action("Go to Liked Songs", "", PaletteAction::Navigate(ViewKind::Liked), &mut items);
        push_action("Go to Local Library", "", PaletteAction::Navigate(ViewKind::Library), &mut items);
        push_action("Open Equalizer", "", PaletteAction::Navigate(ViewKind::Equalizer), &mut items);
        push_action("Open Settings", "", PaletteAction::Navigate(ViewKind::Settings), &mut items);
        push_action("Rescan library", "", PaletteAction::Rescan, &mut items);
        push_action("Toggle queue panel", "", PaletteAction::TogglePanel(PanelKind::Queue), &mut items);
        push_action("Toggle lyrics panel", "", PaletteAction::TogglePanel(PanelKind::Lyrics), &mut items);
        push_action("Toggle mini player", "", PaletteAction::MiniToggle, &mut items);

        // Track matches.
        let query = self.palette_query.trim().to_string();
        let mut matches: Vec<usize> = if query.is_empty() {
            let mut by_plays: Vec<usize> = (0..self.tracks.len()).collect();
            by_plays.sort_by_key(|&i| {
                std::cmp::Reverse(self.tracks.get(i).map(|t| t.play_count).unwrap_or(0))
            });
            by_plays.into_iter().take(6).collect()
        } else {
            self.searcher.search(&self.tracks, &query, 6)
        };
        for idx in matches.drain(..) {
            if let Some(t) = self.tracks.get(idx) {
                items.push(PaletteItem {
                    label: t.title.clone(),
                    hint: format!("{} · {}", t.display_artist(), t.album),
                    action: PaletteAction::PlayTrackId(t.id.clone()),
                });
            }
        }
        items
    }

    fn activate_palette_item(&mut self, i: usize) -> Task<Message> {
        let items = self.palette_items();
        let Some(item) = items.get(i).cloned() else {
            return Task::none();
        };
        self.palette_open = false;
        self.text_focused = false;
        match item.action {
            PaletteAction::TogglePlay => self.toggle_play_inner(),
            PaletteAction::Next => self.next_manual(),
            PaletteAction::Prev => self.prev_track(),
            PaletteAction::Shuffle => {
                self.shuffle = !self.shuffle;
                self.mark_settings_dirty();
                self.refresh_engine_next();
                Task::none()
            }
            PaletteAction::Navigate(view) => {
                self.view = view;
                self.list_offset_rows = 0.0;
                self.selected_row = 0;
                Task::none()
            }
            PaletteAction::Rescan => self.begin_scan(),
            PaletteAction::TogglePanel(panel) => {
                self.right_panel = if self.right_panel == panel {
                    PanelKind::Hidden
                } else {
                    panel
                };
                self.mark_settings_dirty();
                Task::none()
            }
            PaletteAction::MiniToggle => self.toggle_mini_task(),
            PaletteAction::PlayTrackId(id) => {
                match self.tracks.iter().position(|t| t.id == id) {
                    Some(idx) => self.play_from_list_inner(&ListId::All, idx),
                    None => Task::none(),
                }
            }
        }
    }

    // -- tick / events -----------------------------------------------------------

    fn on_tick(&mut self) -> Task<Message> {
        let mut tasks: Vec<Task<Message>> = Vec::new();
        let now = Instant::now();

        // Toasts expire after 5 seconds.
        self.toasts.retain(|t| now.duration_since(t.created) < Duration::from_secs(5));

        // Online-search watchdog: never wedge on "Searching..." forever.
        if self.online_searching {
            let timed_out = self
                .online_search_started
                .map(|t| now.duration_since(t) > Duration::from_secs(45))
                .unwrap_or(false);
            if timed_out {
                self.online_search_gen += 1;
                self.online_searching = false;
                self.online_search_started = None;
                let msg = "Online search timed out. Check your connection and that yt-dlp is installed, then try again."
                    .to_string();
                self.online_error = Some(msg.clone());
                self.toast_error(msg);
            }
        }

        // Debounced settings persistence.
        if self.settings_dirty && now.duration_since(self.last_settings_change) > Duration::from_millis(700) {
            self.save_settings_now();
        }

        if let Some(discord) = &self.discord {
            self.discord_connected = discord.is_connected();
        }

        // OS media events.
        if self.media_keys.is_some() {
            let events = match &self.media_keys {
                Some(mk) => mk.drain_events(),
                None => Vec::new(),
            };
            for ev in events {
                tasks.push(self.handle_media_event(ev));
            }
        }

        // Engine snapshot.
        if let Some(engine) = &self.engine {
            let snap = engine.snapshot();
            if let Some(err) = &snap.error {
                self.toast_error(err.clone());
            }
            // Spectrum: live bars while playing, local decay while paused.
            if snap.playing {
                if !snap.spectrum.is_empty() {
                    self.spectrum = Arc::clone(&snap.spectrum);
                }
            } else if !self.spectrum.is_empty() {
                let decayed: Vec<f32> = self.spectrum.iter().map(|v| v * 0.88).collect();
                if decayed.iter().all(|v| *v < 0.01) {
                    self.spectrum = Arc::new(Vec::new());
                } else if decayed.iter().any(|v| (*v - 0.0).abs() > 0.0001) {
                    self.spectrum = Arc::new(decayed);
                }
            }
            self.is_playing = snap.playing;
            if self.seek_preview.is_none() {
                self.position_secs = snap.position_secs;
            }
            if snap.duration_secs > 0.0 {
                self.duration_secs = snap.duration_secs;
            }
            // Gapless/crossfade promotion sync (with a grace window after
            // manual loads so we never fight the decode thread).
            let manual_grace = self
                .last_manual_load
                .as_ref()
                .map(|(_, at)| now.duration_since(*at) < Duration::from_millis(600))
                .unwrap_or(false);
            if !manual_grace {
                if let (Some(engine_path), Some(current)) =
                    (snap.current_path.as_ref(), self.current_track())
                {
                    let current_path = current.playback_path();
                    if current_path != Some(engine_path) {
                        if let Some(pos) = self
                            .queue
                            .iter()
                            .position(|t| t.playback_path() == Some(engine_path))
                        {
                            self.current_idx = Some(pos);
                            let track = self.queue[pos].clone();
                            self.duration_secs = track.duration_secs;
                            self.position_secs = 0.0;
                            self.last_manual_load = None;
                            tasks.push(self.on_track_started(&track));
                            self.refresh_engine_next();
                        }
                    }
                }
            }
            if snap.ended {
                tasks.push(self.handle_ended());
            }
        }

        // Lyrics auto-scroll.
        if self.right_panel == PanelKind::Lyrics && !self.lyrics.is_empty() {
            let cur = lyrics::active_line(&self.lyrics, self.position_secs);
            if cur != self.last_lyric_line {
                self.last_lyric_line = cur;
                let y = (cur as f32 * LYRIC_LINE_H - 170.0).max(0.0);
                tasks.push(scrollable::scroll_to(
                    scrollable::Id::new("lyrics-scroll"),
                    scrollable::AbsoluteOffset { x: 0.0, y },
                ));
            }
        }

        Task::batch(tasks)
    }

    fn handle_media_event(&mut self, event: MediaControlEvent) -> Task<Message> {
        match event {
            MediaControlEvent::Play => {
                if self.current_idx.is_some() && !self.is_playing {
                    self.toggle_play_inner()
                } else {
                    Task::none()
                }
            }
            MediaControlEvent::Pause => {
                if self.is_playing {
                    self.toggle_play_inner()
                } else {
                    Task::none()
                }
            }
            MediaControlEvent::Toggle => self.toggle_play_inner(),
            MediaControlEvent::Next => self.next_manual(),
            MediaControlEvent::Previous => self.prev_track(),
            MediaControlEvent::Stop => {
                if let Some(engine) = &self.engine {
                    engine.stop();
                }
                self.is_playing = false;
                Task::none()
            }
            MediaControlEvent::SeekBy(direction, dur) => {
                let delta = dur.as_secs_f64();
                let delta = match direction {
                    souvlaki::SeekDirection::Forward => delta,
                    souvlaki::SeekDirection::Backward => -delta,
                };
                self.seek_by(delta);
                Task::none()
            }
            MediaControlEvent::SetPosition(pos) => {
                let secs = pos.0.as_secs_f64();
                if let Some(engine) = &self.engine {
                    engine.seek(secs);
                }
                self.position_secs = secs;
                Task::none()
            }
            MediaControlEvent::SetVolume(v) => {
                self.volume = v.clamp(0.0, 1.0) as f32;
                self.muted = false;
                if let Some(engine) = &self.engine {
                    engine.set_volume(self.volume);
                    engine.set_muted(false);
                }
                if let Some(mk) = &mut self.media_keys {
                    mk.set_playback(self.is_playing, Duration::from_secs_f64(self.position_secs.max(0.0)));
                }
                self.mark_settings_dirty();
                Task::none()
            }
            MediaControlEvent::SetShuffle(on) => {
                self.shuffle = on;
                self.refresh_engine_next();
                self.mark_settings_dirty();
                Task::none()
            }
            MediaControlEvent::Seek(_) | MediaControlEvent::OpenUri(_) | MediaControlEvent::Raise | MediaControlEvent::Quit => {
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn on_raw_event(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                self.on_key_press(key, modifiers)
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if self.palette_open {
                    return Task::none();
                }
                let list_len = self.cached_list(&self.current_list_id()).len();
                let is_list_view = matches!(
                    self.view,
                    ViewKind::Library
                        | ViewKind::Liked
                        | ViewKind::Search
                        | ViewKind::Album(_)
                        | ViewKind::Artist(_)
                        | ViewKind::Playlist(_)
                );
                if is_list_view && list_len > 0 {
                    let dy = match delta {
                        mouse::ScrollDelta::Lines { y, .. } => y,
                        mouse::ScrollDelta::Pixels { y, .. } => y / ROW_H,
                    };
                    let max_off = (list_len as f32 - 1.0).max(0.0);
                    self.list_offset_rows = (self.list_offset_rows - dy * 3.0).clamp(0.0, max_off);
                }
                Task::none()
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if let Some(drag) = &mut self.queue_drag {
                    if drag.start_y.is_none() {
                        drag.start_y = Some(position.y);
                    }
                    drag.current_y = Some(position.y);
                }
                Task::none()
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(drag) = self.queue_drag.take() {
                    let moved = match (drag.start_y, drag.current_y) {
                        (Some(a), Some(b)) => b - a,
                        _ => 0.0,
                    };
                    if moved.abs() < 8.0 {
                        return self.play_queue_at(drag.index);
                    }
                    let rows = (moved / 48.0).round() as i32;
                    let target = (drag.index as i32 + rows).clamp(0, self.queue.len().saturating_sub(1) as i32) as usize;
                    self.move_queue_item(drag.index, target);
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn on_key_press(&mut self, key_pressed: keyboard::Key, modifiers: keyboard::Modifiers) -> Task<Message> {
        let ctrl = modifiers.control() || modifiers.command();
        if self.palette_open {
            match key_pressed.as_ref() {
                keyboard::Key::Named(key::Named::Escape) => {
                    self.palette_open = false;
                    self.text_focused = false;
                }
                keyboard::Key::Named(key::Named::Enter) => {
                    return self.activate_palette_item(self.palette_selected);
                }
                keyboard::Key::Named(key::Named::ArrowUp) => {
                    return self.update(Message::PaletteMove(-1));
                }
                keyboard::Key::Named(key::Named::ArrowDown) => {
                    return self.update(Message::PaletteMove(1));
                }
                _ => {}
            }
            return Task::none();
        }
        match key_pressed.as_ref() {
            keyboard::Key::Character("k") if ctrl => {
                return self.update(Message::PaletteOpen);
            }
            keyboard::Key::Named(key::Named::Space) if !self.text_focused => {
                return self.toggle_play_inner();
            }
            keyboard::Key::Named(key::Named::Escape) => {
                self.text_focused = false;
            }
            keyboard::Key::Named(key::Named::ArrowLeft) if ctrl => {
                self.seek_by(-10.0);
            }
            keyboard::Key::Named(key::Named::ArrowRight) if ctrl => {
                self.seek_by(10.0);
            }
            keyboard::Key::Named(key::Named::ArrowUp) if !self.text_focused => {
                self.selected_row = self.selected_row.saturating_sub(1);
                self.ensure_selected_visible();
            }
            keyboard::Key::Named(key::Named::ArrowDown) if !self.text_focused => {
                let len = self.cached_list(&self.current_list_id()).len();
                if len > 0 && self.selected_row + 1 < len {
                    self.selected_row += 1;
                }
                self.ensure_selected_visible();
            }
            keyboard::Key::Named(key::Named::Enter) if !self.text_focused => {
                let id = self.current_list_id();
                let pos = self.selected_row;
                return self.play_from_list_inner(&id, pos);
            }
            keyboard::Key::Character("m") | keyboard::Key::Character("M")
                if !self.text_focused =>
            {
                return self.update(Message::VolumeMuteToggle);
            }
            keyboard::Key::Character("f") if !self.text_focused => {
                return self.update(Message::LikeCurrentToggle);
            }
            _ => {}
        }
        Task::none()
    }

    fn ensure_selected_visible(&mut self) {
        let sel = self.selected_row as f32;
        if sel < self.list_offset_rows {
            self.list_offset_rows = sel;
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        let interval = if self.is_playing {
            Duration::from_millis(33)
        } else {
            Duration::from_millis(500)
        };
        Subscription::batch(vec![
            iced::time::every(interval).map(Message::Tick),
            event::listen_with(forward_event),
            window::events().map(|(id, ev)| Message::WindowEvent(id, ev)),
        ])
    }

    // -- view -------------------------------------------------------------------

    fn view(&self) -> Element<'_, Message> {
        if self.mini {
            return self.mini_view();
        }
        let palette = self.palette();

        let main: Element<Message> = match &self.view {
            ViewKind::Home => crate::ui::views::home::view(self),
            ViewKind::Search => crate::ui::views::search_view::view(self),
            ViewKind::Equalizer => crate::ui::views::eq::view(self),
            ViewKind::Settings => crate::ui::views::settings_view::view(self),
            ViewKind::Liked
            | ViewKind::Library
            | ViewKind::Album(_)
            | ViewKind::Artist(_)
            | ViewKind::Playlist(_) => {
                let id = self.current_list_id();
                crate::ui::views::collection::view(self, &id)
            }
        };

        let right: Element<Message> = match self.right_panel {
            PanelKind::Hidden => iced::widget::vertical_space().width(Length::Fixed(0.0)).into(),
            PanelKind::Queue => crate::ui::views::queue::view(self),
            PanelKind::Lyrics => crate::ui::views::lyrics_view::view(self),
        };

        let content = row![
            crate::ui::sidebar::view(self),
            container(main).width(Fill).height(Fill),
            right,
        ]
        .height(Fill);

        let base: Element<Message> = container(
            column![
                self.titlebar(palette),
                content,
                crate::ui::player_bar::view(self),
            ]
            .height(Fill),
        )
        .width(Fill)
        .height(Fill)
        .style(move |_t: &iced::Theme| container::Style {
            background: Some(crate::ui::theme::app_background(palette)),
            text_color: Some(TEXT),
            ..Default::default()
        })
        .into();

                let mut layers: Vec<Element<Message>> = vec![base];
        if self.palette_open {
            layers.push(self.palette_overlay(palette));
        }
        if !self.toasts.is_empty() {
            layers.push(self.toasts_overlay(palette));
        }
        stack(layers).into()
    }

    fn titlebar<'a>(&self, palette: Palette) -> Element<'a, Message> {
        let maximize_glyph = if self.maximized { "▣" } else { "▢" };
        let search = text_input("Search your library…  (Ctrl+K)", &self.search_query)
            .id("search-input")
            .on_input(Message::SearchChanged)
            .on_submit(Message::SearchSubmit)
            .padding([8, 12])
            .width(Length::Fixed(360.0))
            .style(crate::ui::theme::text_input_style(palette));

        let drag_zone: Element<Message> = mouse_area(container(
            row![
                text("Æ").size(16).style(move |_t: &iced::Theme| crate::ui::theme::txt(palette.accent)),
                text("AETHER").size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ))
        .on_press(Message::TitlePress)
        .into();

        let controls = row![
            button(text("—").size(14).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                .padding([6, 12])
                .style(crate::ui::theme::button_style(palette, crate::ui::theme::BtnVariant::Icon))
                .on_press(Message::WindowMinimize),
            button(text(maximize_glyph).size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                .padding([6, 12])
                .style(crate::ui::theme::button_style(palette, crate::ui::theme::BtnVariant::Icon))
                .on_press(Message::WindowMaximizeToggle),
            button(text("✕").size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                .padding([6, 12])
                .style(crate::ui::theme::button_style(palette, crate::ui::theme::BtnVariant::Danger))
                .on_press(Message::WindowClose),
        ]
        .spacing(2);

        container(
            row![
                drag_zone,
                iced::widget::horizontal_space().width(Fill),
                search,
                iced::widget::horizontal_space().width(Fill),
                controls,
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .padding([8, 12]),
        )
        .style(|_t: &iced::Theme| container::Style {
            background: Some(SURFACE.into()),
            border: iced::Border {
                color: BORDER,
                width: 1.0,
                radius: iced::border::Radius::new(0.0),
            },
            text_color: Some(TEXT),
            ..Default::default()
        })
        .height(Length::Fixed(52.0))
        .width(Fill)
        .into()
    }

    fn palette_overlay<'a>(&self, palette: Palette) -> Element<'a, Message> {
        let items = self.palette_items();
        let mut list = column![].spacing(2);
        if items.is_empty() {
            list = list.push(text("No matches").size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)));
        }
        for (i, item) in items.iter().enumerate() {
            let selected = i == self.palette_selected;
            let bg = if selected { SURFACE_ALT } else { iced::Color::TRANSPARENT };
            let row_el = container(
                row![
                    text(item.label.clone())
                        .size(14)
                        .style(move |_t: &iced::Theme| crate::ui::theme::txt(if selected { TEXT } else { TEXT_DIM }))
                        .width(Fill),
                    text(item.hint.clone()).size(11).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)),
                ]
                .spacing(10)
                .padding([9, 12]),
            )
            .style(move |_t: &iced::Theme| container::Style {
                background: Some(bg.into()),
                border: iced::Border {
                    color: if selected { palette.accent_dim } else { BORDER },
                    width: 1.0,
                    radius: iced::border::Radius::new(8.0),
                },
                ..Default::default()
            });
            list = list.push(mouse_area(row_el).on_press(Message::PaletteSelect(i)));
        }

        let card = container(
            column![
                text_input("Type a command or search tracks…", &self.palette_query)
                    .id("palette-input")
                    .on_input(Message::PaletteQueryChanged)
                    .on_submit(Message::PaletteConfirm)
                    .padding(12)
                    .style(crate::ui::theme::text_input_style(palette)),
                scrollable(list).height(Length::Fixed(320.0)).width(Fill).style(crate::ui::theme::scrollable_style(palette)),
            ]
            .spacing(10)
            .padding(14),
        )
        .width(Length::Fixed(560.0))
        .style(|_t: &iced::Theme| container::Style {
            background: Some(SURFACE.into()),
            border: iced::Border {
                color: BORDER,
                width: 1.0,
                radius: iced::border::Radius::new(14.0),
            },
            text_color: Some(TEXT),
            ..Default::default()
        });

        let dimmed = mouse_area(
            container(iced::widget::vertical_space())
                .width(Fill)
                .height(Fill)
                .style(|_t: &iced::Theme| container::Style {
                    background: Some(iced::Color { r: 0.0, g: 0.0, b: 0.0, a: 0.63 }.into()),
                    ..Default::default()
                }),
        )
        .on_press(Message::PaletteClose);

        stack![
            dimmed,
            container(card).width(Fill).height(Fill).center_x(Fill).center_y(Length::Fixed(180.0)),
        ]
        .into()
    }

    fn toasts_overlay<'a>(&self, palette: Palette) -> Element<'a, Message> {
        let mut col = column![].spacing(8);
        for toast in &self.toasts {
            let (accent, label) = match toast.kind {
                ToastKind::Info => (palette.accent, ""),
                ToastKind::Success => (palette.accent, "Done · "),
                ToastKind::Error => (crate::ui::theme::DANGER, "Error · "),
            };
            col = col.push(
                container(
                    row![
                        container(iced::widget::vertical_space())
                            .width(Length::Fixed(3.0))
                            .height(Length::Fixed(30.0))
                            .style(move |_t: &iced::Theme| container::Style {
                                background: Some(accent.into()),
                                ..Default::default()
                            }),
                        text(format!("{label}{}", toast.text))
                            .size(13)
                            .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
                        button(text("×").size(15).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                            .padding([2, 6])
                            .style(crate::ui::theme::button_style(palette, crate::ui::theme::BtnVariant::Icon))
                            .on_press(Message::ToastDismiss(toast.id)),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .padding([8, 12]),
                )
                .style(|_t: &iced::Theme| container::Style {
                    background: Some(SURFACE_ALT.into()),
                    border: iced::Border {
                        color: BORDER,
                        width: 1.0,
                        radius: iced::border::Radius::new(10.0),
                    },
                    text_color: Some(TEXT),
                    ..Default::default()
                })
                .width(Length::Fixed(360.0)),
            );
        }
        container(col)
            .width(Fill)
            .height(Fill)
            .align_right(Fill)
            .padding(14)
            .into()
    }

    fn mini_view(&self) -> Element<'_, Message> {
        let palette = self.palette();
        let current = self.current_track();
        let title = current.map(|t| t.title.clone()).unwrap_or_else(|| "Nothing playing".to_string());
        let artist = current
            .map(|t| t.display_artist().to_string())
            .unwrap_or_else(|| "AETHER".to_string());
        let play_glyph = if self.is_playing { "❚❚" } else { "▶" };
        let duration = if self.duration_secs > 0.0 {
            self.duration_secs
        } else {
            current.map(|t| t.duration_secs).unwrap_or(0.0)
        };
        let progress = if duration > 0.0 {
            (self.position_secs / duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };

        let cover: Element<Message> = match current.and_then(|t| self.cover_handle_for(t)) {
            Some(h) => iced::widget::Image::new(h).width(64).height(64).into(),
            None => container(text("Æ").size(20).style(move |_t: &iced::Theme| crate::ui::theme::txt(palette.accent)))
                .width(Length::Fixed(64.0))
                .height(Length::Fixed(64.0))
                .center_x(Length::Fixed(64.0))
                .center_y(Length::Fixed(64.0))
                .style(|_t: &iced::Theme| alt_container(10.0))
                .into(),
        };

        container(
            column![
                mouse_area(
                    row![
                        cover,
                        column![
                            text(title).size(15).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
                            text(artist).size(12).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
                        ]
                        .spacing(2),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::TitlePress),
                crate::ui::visualizer::seekbar_view(
                    progress,
                    self.spectrum.clone(),
                    palette.accent,
                    SURFACE_ALT,
                    TEXT,
                ),
                row![
                    button(text("⏮").size(15).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
                        .padding([6, 10])
                        .style(crate::ui::theme::button_style(palette, crate::ui::theme::BtnVariant::Icon))
                        .on_press(Message::PrevTrack),
                    button(text(play_glyph).size(17).style(|_t: &iced::Theme| crate::ui::theme::txt(Color::BLACK)))
                        .padding([8, 13])
                        .style(crate::ui::theme::button_style(palette, crate::ui::theme::BtnVariant::Primary))
                        .on_press(Message::TogglePlay),
                    button(text("⏭").size(15).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
                        .padding([6, 10])
                        .style(crate::ui::theme::button_style(palette, crate::ui::theme::BtnVariant::Icon))
                        .on_press(Message::NextTrack),
                    iced::widget::horizontal_space().width(Fill),
                    text(format!(
                        "{} / {}",
                        format_time(self.position_secs),
                        format_time(duration)
                    ))
                    .size(11)
                    .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
                    button(text("⛶").size(14).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                        .padding([6, 9])
                        .style(crate::ui::theme::button_style(palette, crate::ui::theme::BtnVariant::Icon))
                        .on_press(Message::MiniToggle),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(8)
            .padding(14),
        )
        .style(|_t: &iced::Theme| container::Style {
            background: Some(SURFACE.into()),
            border: iced::Border {
                color: BORDER,
                width: 1.0,
                radius: iced::border::Radius::new(14.0),
            },
            text_color: Some(TEXT),
            ..Default::default()
        })
        .width(Fill)
        .height(Fill)
        .into()
    }
}

// ---------------------------------------------------------------------------
// Free helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct PaletteItem {
    label: String,
    hint: String,
    action: PaletteAction,
}

#[derive(Debug, Clone)]
enum PaletteAction {
    TogglePlay,
    Next,
    Prev,
    Shuffle,
    Navigate(ViewKind),
    Rescan,
    TogglePanel(PanelKind),
    MiniToggle,
    PlayTrackId(String),
}

fn forward_event(event: Event, status: event::Status, _id: window::Id) -> Option<Message> {
    if status == event::Status::Captured {
        return None;
    }
    match &event {
        Event::Keyboard(_) | Event::Mouse(_) => Some(Message::RawEvent(event)),
        _ => None,
    }
}

fn synthetic_id(online: &OnlineTrack) -> String {
    hash_str(&online.webpage_url)
}

fn synthetic_online_track(online: &OnlineTrack) -> Track {
    let mut t = Track::new_local(PathBuf::new());
    t.id = synthetic_id(online);
    t.title = online.title.clone();
    t.artist = online.artist.clone();
    t.album = "Online".to_string();
    t.duration_secs = online.duration_secs;
    t.source = TrackSource::Remote {
        webpage: online.webpage_url.clone(),
        cache_path: None,
    };
    t
}

fn load_settings(path: &Path) -> PersistedSettings {
    match std::fs::read_to_string(path) {
        Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
        Err(_) => PersistedSettings::default(),
    }
}

// Lyric row height used for auto-scroll maths. Kept in sync with
// `ui::views::lyrics_view::LYRIC_LINE_H`.
pub const LYRIC_LINE_H: f32 = 34.0;
