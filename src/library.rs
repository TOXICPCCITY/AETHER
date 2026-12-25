//! Library model: scanning, album grouping, language/region resolution and
//! the on-disk JSON database.

use crate::json::Json;
use crate::lang;
use crate::meta::{self, Cover, Meta};
use crate::util;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Track {
    pub id: String,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub composer: String,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub genre: String,
    pub language: String,
    pub region: String,
    pub duration_ms: u64,
    pub bitrate: u32,
    pub sample_rate: u32,
    pub channels: u16,
    pub format: String,
    pub file_size: u64,
    pub mtime_ms: u64,
    pub album_id: String,
    pub has_cover: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    pub genre: String,
    pub language: String,
    pub region: String,
    pub track_ids: Vec<String>,
    pub duration_ms: u64,
    pub cover: Option<String>,
    pub cover_mime: String,
    pub mtime_ms: u64,
    pub track_count: usize,
    pub favorite: bool,
    pub play_count: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Library {
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub scanned_at: u128,
    pub roots: Vec<String>,
    pub file_count: u64,
    pub format_counts: Vec<(String, u64)>,
}

impl Library {
    pub fn track_by_id(&self, id: &str) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    pub fn album_by_id(&self, id: &str) -> Option<&Album> {
        self.albums.iter().find(|a| a.id == id)
    }

    pub fn album_tracks(&self, album: &Album) -> Vec<&Track> {
        let mut v: Vec<&Track> = album
            .track_ids
            .iter()
            .filter_map(|id| self.track_by_id(id))
            .collect();
        v.sort_by(|a, b| {
            a.disc_no
                .unwrap_or(0)
                .cmp(&b.disc_no.unwrap_or(0))
                .then(a.track_no.unwrap_or(0).cmp(&b.track_no.unwrap_or(0)))
                .then(a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        v
    }

    pub fn artists(&self) -> Vec<(String, Vec<String>)> {
        let mut map: HashMap<String, Vec<String>> = HashMap::new();
        for a in &self.albums {
            map.entry(artist_name(&a.artist))
                .or_default()
                .push(a.id.clone());
        }
        let mut v: Vec<(String, Vec<String>)> = map.into_iter().collect();
        v.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        v
    }

    /// (language, region, genre) facet counts over albums.
    pub fn facet_counts(&self) -> (Vec<(String, u64)>, Vec<(String, u64)>, Vec<(String, u64)>) {
        let mut langs: HashMap<String, u64> = HashMap::new();
        let mut regions: HashMap<String, u64> = HashMap::new();
        let mut genres: HashMap<String, u64> = HashMap::new();
        for a in &self.albums {
            *langs.entry(lang_key(&a.language)).or_insert(0) += 1;
            *regions
                .entry(if a.region.trim().is_empty() {
                    "global".to_string()
                } else {
                    a.region.trim().to_ascii_lowercase()
                })
                .or_insert(0) += 1;
            let g = if a.genre.trim().is_empty() {
                "Uncategorised".to_string()
            } else {
                a.genre.clone()
            };
            *genres.entry(g).or_insert(0) += 1;
        }
        let mut lv: Vec<(String, u64)> = langs.into_iter().collect();
        lv.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut rv: Vec<(String, u64)> = regions.into_iter().collect();
        rv.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut gv: Vec<(String, u64)> = genres.into_iter().collect();
        gv.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        (lv, rv, gv)
    }

    // ------------------------------------------------------------ JSON db

    pub fn to_json(&self) -> Json {
        let tracks: Vec<Json> = self.tracks.iter().map(track_json).collect();
        let albums: Vec<Json> = self.albums.iter().map(album_json).collect();
        let formats: Vec<Json> = self
            .format_counts
            .iter()
            .map(|(k, v)| {
                crate::jobject! {
                    "format": Json::str(k.clone()),
                    "count": Json::Num(*v as f64)
                }
            })
            .collect();
        crate::jobject! {
            "version": Json::Num(1.0),
            "scanned_at": Json::Num(self.scanned_at as f64),
            "roots": Json::Arr(self.roots.iter().map(|r| Json::str(r.clone())).collect()),
            "file_count": Json::Num(self.file_count as f64),
            "formats": Json::Arr(formats),
            "albums": Json::Arr(albums),
            "tracks": Json::Arr(tracks)
        }
    }

    pub fn from_json(text: &str) -> Option<Library> {
        let v = crate::json::parse(text).ok()?;
        let mut lib = Library::default();
        lib.scanned_at = v
            .get("scanned_at")
            .and_then(|x| x.as_u64())
            .unwrap_or(0) as u128;
        lib.file_count = v.get("file_count").and_then(|x| x.as_u64()).unwrap_or(0);
        if let Some(roots) = v.get("roots").and_then(|x| x.as_arr()) {
            for r in roots {
                if let Some(s) = r.as_str() {
                    lib.roots.push(s.to_string());
                }
            }
        }
        if let Some(fmts) = v.get("formats").and_then(|x| x.as_arr()) {
            for f in fmts {
                let k = f
                    .get("format")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                let c = f.get("count").and_then(|x| x.as_u64()).unwrap_or(0);
                if !k.is_empty() {
                    lib.format_counts.push((k, c));
                }
            }
        }
        if let Some(tracks) = v.get("tracks").and_then(|x| x.as_arr()) {
            for t in tracks {
                lib.tracks.push(track_from_json(t));
            }
        }
        if let Some(albums) = v.get("albums").and_then(|x| x.as_arr()) {
            for a in albums {
                lib.albums.push(album_from_json(a));
            }
        }
        Some(lib)
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, self.to_json().to_string())?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn load(path: &Path) -> Option<Library> {
        let text = std::fs::read_to_string(path).ok()?;
        Library::from_json(&text)
    }
}

pub fn artist_name(a: &str) -> String {
    let t = a.trim();
    if t.is_empty() {
        "Unknown Artist".to_string()
    } else {
        t.to_string()
    }
}

pub fn lang_key(code: &str) -> String {
    let c = lang::normalize_code(code);
    if c.trim().is_empty() {
        "unknown".to_string()
    } else {
        c
    }
}

pub fn album_accent(id: &str) -> String {
    let h = util::stable_id(&[id]);
    let hue = u64::from_str_radix(&h[..4], 16).unwrap_or(0) % 360;
    format!("hsl({}, 90%, 62%)", hue)
}

// ------------------------------------------------------------- json (db)

fn track_json(t: &Track) -> Json {
    crate::jobject! {
        "id": Json::str(t.id.clone()),
        "path": Json::str(t.path.clone()),
        "title": Json::str(t.title.clone()),
        "artist": Json::str(t.artist.clone()),
        "album": Json::str(t.album.clone()),
        "album_artist": Json::str(t.album_artist.clone()),
        "composer": Json::str(t.composer.clone()),
        "year": opt_i(t.year),
        "track_no": opt_u(t.track_no),
        "disc_no": opt_u(t.disc_no),
        "genre": Json::str(t.genre.clone()),
        "language": Json::str(t.language.clone()),
        "region": Json::str(t.region.clone()),
        "duration_ms": Json::Num(t.duration_ms as f64),
        "bitrate": Json::Num(t.bitrate as f64),
        "sample_rate": Json::Num(t.sample_rate as f64),
        "channels": Json::Num(t.channels as f64),
        "format": Json::str(t.format.clone()),
        "file_size": Json::Num(t.file_size as f64),
        "mtime_ms": Json::Num(t.mtime_ms as f64),
        "album_id": Json::str(t.album_id.clone()),
        "has_cover": Json::Bool(t.has_cover)
    }
}

fn track_from_json(v: &Json) -> Track {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    Track {
        id: s("id"),
        path: s("path"),
        title: s("title"),
        artist: s("artist"),
        album: s("album"),
        album_artist: s("album_artist"),
        composer: s("composer"),
        year: v.get("year").and_then(|x| x.as_i64()).map(|x| x as i32),
        track_no: v.get("track_no").and_then(|x| x.as_u64()).map(|x| x as u32),
        disc_no: v.get("disc_no").and_then(|x| x.as_u64()).map(|x| x as u32),
        genre: s("genre"),
        language: s("language"),
        region: s("region"),
        duration_ms: v.get("duration_ms").and_then(|x| x.as_u64()).unwrap_or(0),
        bitrate: v.get("bitrate").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
        sample_rate: v.get("sample_rate").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
        channels: v.get("channels").and_then(|x| x.as_u64()).unwrap_or(0) as u16,
        format: s("format"),
        file_size: v.get("file_size").and_then(|x| x.as_u64()).unwrap_or(0),
        mtime_ms: v.get("mtime_ms").and_then(|x| x.as_u64()).unwrap_or(0),
        album_id: s("album_id"),
        has_cover: v
            .get("has_cover")
            .and_then(|x| x.as_bool())
            .unwrap_or(false),
    }
}

fn album_json(a: &Album) -> Json {
    crate::jobject! {
        "id": Json::str(a.id.clone()),
        "title": Json::str(a.title.clone()),
        "artist": Json::str(a.artist.clone()),
        "year": opt_i(a.year),
        "genre": Json::str(a.genre.clone()),
        "language": Json::str(a.language.clone()),
        "region": Json::str(a.region.clone()),
        "track_ids": Json::Arr(a.track_ids.iter().map(|t| Json::str(t.clone())).collect()),
        "duration_ms": Json::Num(a.duration_ms as f64),
        "cover": match &a.cover {
            Some(c) => Json::str(c.clone()),
            None => Json::Null
        },
        "cover_mime": Json::str(a.cover_mime.clone()),
        "mtime_ms": Json::Num(a.mtime_ms as f64),
        "track_count": Json::Num(a.track_count as f64),
        "favorite": Json::Bool(a.favorite),
        "play_count": Json::Num(a.play_count as f64)
    }
}

fn album_from_json(v: &Json) -> Album {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let track_ids = v
        .get("track_ids")
        .and_then(|x| x.as_arr())
        .map(|a| {
            a.iter()
                .filter_map(|t| t.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    Album {
        id: s("id"),
        title: s("title"),
        artist: s("artist"),
        year: v.get("year").and_then(|x| x.as_i64()).map(|x| x as i32),
        genre: s("genre"),
        language: s("language"),
        region: s("region"),
        track_count: v
            .get("track_count")
            .and_then(|x| x.as_u64())
            .unwrap_or(0) as usize,
        track_ids,
        duration_ms: v.get("duration_ms").and_then(|x| x.as_u64()).unwrap_or(0),
        cover: v
            .get("cover")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string()),
        cover_mime: s("cover_mime"),
        mtime_ms: v.get("mtime_ms").and_then(|x| x.as_u64()).unwrap_or(0),
        favorite: v
            .get("favorite")
            .and_then(|x| x.as_bool())
            .unwrap_or(false),
        play_count: v
            .get("play_count")
            .and_then(|x| x.as_u64())
            .unwrap_or(0),
    }
}

fn opt_i(v: Option<i32>) -> Json {
    match v {
        Some(n) => Json::Num(n as f64),
        None => Json::Null,
    }
}

fn opt_u(v: Option<u32>) -> Json {
    match v {
        Some(n) => Json::Num(n as f64),
        None => Json::Null,
    }
}

// ------------------------------------------------------------- scanning

pub struct ScanResult {
    pub library: Library,
    pub files: usize,
    pub changed: usize,
    pub errors: usize,
    pub elapsed_ms: u128,
}

fn mtime_ms(m: &std::fs::Metadata) -> u64 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Scan every configured root and rebuild the library.
pub fn scan(roots: &[PathBuf], data_dir: &Path, previous: Option<&Library>) -> ScanResult {
    let t0 = util::now_millis();
    let mut files: Vec<PathBuf> = Vec::new();
    for root in roots {
        if root.is_file() {
            if util::is_audio(&root.to_string_lossy()) {
                files.push(root.clone());
            }
        } else {
            util::walk_audio(root, &mut files, 0);
        }
    }
    files.sort();
    files.dedup();
    let total_files = files.len();

    let mut cache: HashMap<String, Track> = HashMap::new();
    if let Some(prev) = previous {
        for t in &prev.tracks {
            cache.insert(t.path.clone(), t.clone());
        }
    }

    let covers_dir = data_dir.join("covers");
    let _ = std::fs::create_dir_all(&covers_dir);

    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 16);
    let chunk = (files.len() + workers - 1) / workers;

    let mut parsed: Vec<Track> = Vec::with_capacity(files.len());
    let mut changed = 0usize;
    let mut errors = 0usize;

    let cache_root = data_dir.to_path_buf();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for slice in files.chunks(chunk.max(1)) {
            let cache_ref = &cache;
            let cache_root = cache_root.clone();
            handles.push(scope.spawn(move || -> (Vec<Track>, usize, usize) {
                let mut out = Vec::new();
                let mut ch = 0;
                let mut er = 0;
                let mut cover_done: HashMap<String, ()> = HashMap::new();
                for path in slice {
                    let meta_size = match std::fs::metadata(path) {
                        Ok(m) => m,
                        Err(_) => {
                            er += 1;
                            continue;
                        }
                    };
                    let size = meta_size.len();
                    let mtime = mtime_ms(&meta_size);
                    let key = path.to_string_lossy().into_owned();
                    if let Some(prev) = cache_ref.get(&key) {
                        if prev.file_size == size && prev.mtime_ms == mtime {
                            out.push(prev.clone());
                            continue;
                        }
                    }
                    ch += 1;
                    match meta::read_meta(path) {
                        Some(m) => {
                            let cover: Option<Cover> = m.cover.clone();
                            let mut t = build_track(path, &m, size, mtime);
                            if let Some(c) = cover {
                                t.has_cover = true;
                                if cover_done.insert(t.album_id.clone(), ()).is_none() {
                                    let _ = meta::cache_cover(&cache_root, &t.album_id, &c);
                                }
                            }
                            out.push(t);
                        }
                        None => er += 1,
                    }
                }
                (out, ch, er)
            }));
        }
        for h in handles {
            if let Ok((mut v, ch, er)) = h.join() {
                parsed.append(&mut v);
                changed += ch;
                errors += er;
            }
        }
    });

    let mut lib = build_library(parsed, roots, total_files as u64);
    attach_covers(&mut lib, &covers_dir);
    lib.scanned_at = util::now_millis();
    let elapsed = util::now_millis() - t0;
    ScanResult {
        library: lib,
        files: total_files,
        changed,
        errors,
        elapsed_ms: elapsed,
    }
}

fn build_track(path: &Path, m: &Meta, size: u64, mtime: u64) -> Track {
    let title = util::clean_tag(&m.title);
    let artist = util::clean_tag(&m.artist);
    let album = util::clean_tag(&m.album);
    let album_artist = util::clean_tag(&m.album_artist);
    let album_artist_display = if album_artist.is_empty() {
        artist.clone()
    } else {
        album_artist
    };
    let group_album = if m.album.trim().is_empty() {
        format!("\u{1}{}", title)
    } else {
        album.clone()
    };
    let album_id = util::stable_id(&[
        "album",
        &album_artist_display.to_lowercase(),
        &group_album.to_lowercase(),
    ]);
    let track_id = util::stable_id(&["track", &path.to_string_lossy()]);
    Track {
        id: track_id,
        path: path.to_string_lossy().into_owned(),
        title: if title.is_empty() {
            util::base_name(&path.to_string_lossy())
        } else {
            title
        },
        artist: artist_name(&artist),
        album: if album.is_empty() { String::new() } else { album },
        album_artist: album_artist_display,
        composer: util::clean_tag(&m.composer),
        year: m.year,
        track_no: m.track_no,
        disc_no: m.disc_no,
        genre: util::clean_tag(&m.genre),
        language: lang_key(&m.language),
        region: util::clean_tag(&m.region).to_ascii_lowercase(),
        duration_ms: m.duration_ms,
        bitrate: m.bitrate_kbps,
        sample_rate: m.sample_rate,
        channels: m.channels,
        format: m.format.clone(),
        file_size: size,
        mtime_ms: mtime,
        album_id,
        has_cover: false,
    }
}

fn build_library(tracks: Vec<Track>, roots: &[PathBuf], file_count: u64) -> Library {
    let mut albums_map: HashMap<String, Album> = HashMap::new();
    let mut order: Vec<String> = Vec::new();

    for t in tracks.iter().cloned() {
        let id = t.album_id.clone();
        if !albums_map.contains_key(&id) {
            let mut album = Album {
                id: id.clone(),
                title: if t.album.is_empty() {
                    t.title.clone()
                } else {
                    t.album.clone()
                },
                artist: artist_name(&t.album_artist),
                year: t.year,
                genre: t.genre.clone(),
                language: String::new(),
                region: String::new(),
                track_ids: Vec::new(),
                duration_ms: 0,
                cover: None,
                cover_mime: "image/jpeg".into(),
                mtime_ms: 0,
                track_count: 0,
                favorite: false,
                play_count: 0,
            };
            if album.title.trim().is_empty() {
                album.title = "Untitled Album".into();
            }
            order.push(id.clone());
            albums_map.insert(id.clone(), album);
        }
        let album = albums_map.get_mut(&id).unwrap();
        if album.year.is_none() {
            album.year = t.year;
        }
        if album.genre.trim().is_empty() && !t.genre.trim().is_empty() {
            album.genre = t.genre.clone();
        }
        album.track_ids.push(t.id.clone());
        album.duration_ms += t.duration_ms;
        album.mtime_ms = album.mtime_ms.max(t.mtime_ms);
    }

    let mut albums: Vec<Album> = Vec::with_capacity(order.len());
    for id in &order {
        let mut a = albums_map.remove(id).unwrap();
        a.track_count = a.track_ids.len();
        albums.push(a);
    }
    albums.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then(a.artist.to_lowercase().cmp(&b.artist.to_lowercase()))
    });

    let mut format_counts: HashMap<String, u64> = HashMap::new();
    for t in &tracks {
        *format_counts.entry(t.format.clone()).or_insert(0) += 1;
    }
    let mut formats: Vec<(String, u64)> = format_counts.into_iter().collect();
    formats.sort_by(|a, b| b.1.cmp(&a.1));

    let mut lib = Library {
        tracks,
        albums,
        scanned_at: 0,
        roots: roots.iter().map(|p| p.display().to_string()).collect(),
        file_count,
        format_counts: formats,
    };
    resolve_from_tracks(&mut lib);
    lib
}

/// Derive each album's language / region / genre / year from its tracks.
pub fn resolve_from_tracks(lib: &mut Library) {
    let snapshot: Vec<Track> = lib.tracks.clone();
    for album in lib.albums.iter_mut() {
        let mut lang_counts: HashMap<String, usize> = HashMap::new();
        let mut region_counts: HashMap<String, usize> = HashMap::new();
        let mut genre_counts: HashMap<String, usize> = HashMap::new();
        let mut year_votes: HashMap<i32, usize> = HashMap::new();
        for t in snapshot.iter().filter(|t| t.album_id == album.id) {
            let lk = lang_key(&t.language);
            if lk != "unknown" && !lk.is_empty() {
                *lang_counts.entry(lk).or_insert(0) += 1;
            }
            let rk = t.region.trim().to_ascii_lowercase();
            if !rk.is_empty() {
                *region_counts.entry(rk).or_insert(0) += 1;
            }
            let g = t.genre.trim().to_string();
            if !g.is_empty() {
                *genre_counts.entry(g).or_insert(0) += 1;
            }
            if let Some(y) = t.year {
                *year_votes.entry(y).or_insert(0) += 1;
            }
        }
        if let Some((best, _)) = lang_counts.into_iter().max_by_key(|(_, c)| *c) {
            album.language = best;
        } else if let Some(g) = lang::guess_language_from_genre(&album.genre) {
            album.language = g.to_string();
        } else if let Some(a) = lang::guess_language_from_artist(&album.artist) {
            album.language = a.to_string();
        } else {
            album.language = "unknown".to_string();
        }
        if let Some((best, _)) = region_counts.into_iter().max_by_key(|(_, c)| *c) {
            album.region = best;
        } else {
            album.region = lang::region_for_lang(&album.language).to_string();
        }
        if let Some((best, _)) = genre_counts.into_iter().max_by_key(|(_, c)| *c) {
            album.genre = best;
        }
        if let Some((best, _)) = year_votes.into_iter().max_by_key(|(_, c)| *c) {
            album.year = Some(best);
        }
    }
}

/// Apply per-album user overrides (language, region, genre, title, ...).
pub fn apply_overrides(lib: &mut Library, overrides: &HashMap<String, Json>) {
    if overrides.is_empty() {
        return;
    }
    for album in lib.albums.iter_mut() {
        let ov = match overrides.get(&album.id) {
            Some(o) => o,
            None => continue,
        };
        let mut new_lang: Option<String> = None;
        let mut new_region: Option<String> = None;
        if let Some(v) = ov.get("language").and_then(|x| x.as_str()) {
            let v = lang_key(v);
            if !v.is_empty() {
                new_lang = Some(v.clone());
                new_region = Some(
                    ov.get("region")
                        .and_then(|x| x.as_str())
                        .map(|r| r.trim().to_string())
                        .filter(|r| !r.is_empty())
                        .unwrap_or_else(|| lang::region_for_lang(&v).to_string()),
                );
            }
        }
        if let Some(v) = ov.get("region").and_then(|x| x.as_str()) {
            let v = v.trim().to_string();
            if !v.is_empty() {
                new_region = Some(v);
            }
        }
        if let Some(v) = ov.get("genre").and_then(|x| x.as_str()) {
            let v = v.trim().to_string();
            if !v.is_empty() {
                album.genre = v;
            }
        }
        if let Some(v) = ov.get("title").and_then(|x| x.as_str()) {
            let v = v.trim().to_string();
            if !v.is_empty() {
                album.title = v;
            }
        }
        if let Some(v) = ov.get("artist").and_then(|x| x.as_str()) {
            let v = v.trim().to_string();
            if !v.is_empty() {
                album.artist = v;
            }
        }
        if let Some(v) = ov.get("year").and_then(|x| x.as_i64()) {
            album.year = Some(v as i32);
        }
        if let Some(l) = &new_lang {
            album.language = l.clone();
        }
        if let Some(r) = &new_region {
            album.region = r.clone();
        }
    }
    for t in lib.tracks.iter_mut() {
        if let Some(album) = lib.albums.iter().find(|a| a.id == t.album_id) {
            t.language = album.language.clone();
            t.region = album.region.clone();
        }
    }
}

/// Point albums at cached cover files that actually exist.
pub fn attach_covers(lib: &mut Library, covers_dir: &Path) {
    for album in lib.albums.iter_mut() {
        for ext in ["jpg", "png", "gif", "webp", "bmp"] {
            let p = covers_dir.join(format!("{}.{}", album.id, ext));
            if p.exists() {
                album.cover = Some(p.to_string_lossy().into_owned());
                album.cover_mime = util::mime_for_ext(ext).to_string();
                break;
            }
        }
    }
}

/// Language options for the settings UI.
pub fn language_options() -> Vec<Json> {
    lang::LANGS
        .iter()
        .map(|l| {
            crate::jobject! {
                "code": Json::str(l.code),
                "name": Json::str(l.name),
                "native": Json::str(l.native),
                "flag": Json::str(l.flag),
                "region": Json::str(l.region)
            }
        })
        .collect()
}

pub fn region_options() -> Vec<Json> {
    lang::REGIONS
        .iter()
        .map(|r| {
            crate::jobject! {
                "key": Json::str(r.key),
                "name": Json::str(r.name),
                "flag": Json::str(r.flag),
                "blurb": Json::str(r.blurb)
            }
        })
        .collect()
}
