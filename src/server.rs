//! HTTP routing: the JSON API, audio streaming and static web client.

use crate::http::{Body, Request, Response};
use crate::json::Json;
use crate::lang;
use crate::web_web_library::{self, Album, Library, Track};
use crate::util;
use crate::Config;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};


#[derive(Clone, Debug, Default)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub track_ids: Vec<String>,
    pub accent: String,
    pub created_ms: u128,
}

#[derive(Clone, Debug, Default)]
pub struct UserData {
    pub settings: Json,
    pub overrides: HashMap<String, Json>,
    pub favorites: Vec<String>,
    pub play_counts: HashMap<String, u64>,
    pub recents: Vec<String>,
    pub playlists: Vec<Playlist>,
}

#[derive(Clone, Debug, Default)]
pub struct ScanStatus {
    pub running: bool,
    pub started_at: u128,
    pub finished_at: u128,
    pub files: usize,
    pub changed: usize,
    pub errors: usize,
    pub elapsed_ms: u128,
    pub message: String,
}

pub struct State {
    pub config: Config,
    pub library: Arc<Mutex<Library>>,
    pub user: Arc<Mutex<UserData>>,
    pub db_path: PathBuf,
    pub user_path: PathBuf,
    pub scan: Arc<Mutex<ScanStatus>>,
    pub web_dir: PathBuf,
    pub started_ms: u128,
}

fn default_settings(library_dirs: &[PathBuf]) -> Json {
    let dirs: Vec<Json> = library_dirs
        .iter()
        .map(|p| Json::str(p.display().to_string()))
        .collect();
    crate::jobject! {
        "accent": Json::str("cyan"),
        "theme": Json::str("midnight"),
        "glass": Json::Num(0.82),
        "density": Json::str("cozy"),
        "volume": Json::Num(0.8),
        "muted": Json::Bool(false),
        "crossfade": Json::Num(0.0),
        "autoplay": Json::Bool(true),
        "gapless": Json::Bool(true),
        "visualizer": Json::str("bars"),
        "eq_enabled": Json::Bool(false),
        "eq_preset": Json::str("flat"),
        "eq_bands": Json::Arr(vec![Json::Num(0.0); 10]),
        "library_dirs": Json::Arr(dirs),
        "scrobble": Json::Bool(false),
        "theme_mode": Json::str("auto")
    }
}

impl State {
    pub fn new(config: Config) -> State {
        let data_dir = config.data_dir.clone();
        let covers_dir = data_dir.join("covers");
        let _ = std::fs::create_dir_all(&covers_dir);
        let db_path = data_dir.join("library.json");
        let user_path = data_dir.join("user.json");

        let library = Library::load(&db_path).unwrap_or_default();
        let user = load_user(&user_path).unwrap_or_else(|| UserData {
            settings: default_settings(&config.library_dirs),
            ..Default::default()
        });

        let web_dir = resolve_web_dir(config.web_dir.clone());

        State {
            config,
            library: Arc::new(Mutex::new(library)),
            user: Arc::new(Mutex::new(user)),
            db_path,
            user_path,
            scan: Arc::new(Mutex::new(ScanStatus::default())),
            web_dir,
            started_ms: util::now_millis(),
        }
    }

    pub fn scan(&self) -> ScanStatus {
        self.spawn_scan(true)
    }

    /// Kick off a library scan. When `block` is set the caller waits.
    pub fn spawn_scan(&self, block: bool) -> ScanStatus {
        {
            let mut s = self.scan.lock().unwrap();
            if s.running {
                return s.clone();
            }
            *s = ScanStatus {
                running: true,
                started_at: util::now_millis(),
                message: "scanning library".into(),
                ..Default::default()
            };
        }
        let roots = self.config.library_dirs.clone();
        let data_dir = self.config.data_dir.clone();
        let db_path = self.db_path.clone();
        let scan_arc = Arc::clone(&self.scan);
        let lib_arc = Arc::clone(&self.library);
        let user_arc = Arc::clone(&self.user);
        let previous = { self.library.lock().unwrap().clone() };

        let handle = std::thread::spawn(move || {
            let result = web_library::scan(&roots, &data_dir, Some(&previous));
            let files = result.files;
            let changed = result.changed;
            let errors = result.errors;
            let elapsed = result.elapsed_ms;
            let overrides = user_arc.lock().unwrap().overrides.clone();
            let mut scanned_library = result.library;
            web_library::apply_overrides(&mut scanned_library, &overrides);
            let _ = scanned_library.save(&db_path);
            {
                let mut lib = lib_arc.lock().unwrap();
                *lib = scanned_library;
            }
            let mut s = scan_arc.lock().unwrap();
            s.running = false;
            s.finished_at = util::now_millis();
            s.files = files;
            s.changed = changed;
            s.errors = errors;
            s.elapsed_ms = elapsed;
            s.message = if errors > 0 {
                format!("indexed {} files ({} unreadable)", files, errors)
            } else {
                format!("indexed {} files", files)
            };
        });
        if block {
            let _ = handle.join();
        }
        self.scan.lock().unwrap().clone()
    }

    fn save_user(&self) {
        let user = self.user.lock().unwrap();
        let _ = save_user(&self.user_path, &user);
    }

    fn save_library(&self) {
        let lib = self.library.lock().unwrap();
        let _ = lib.save(&self.db_path);
    }

    // ------------------------------------------------------------- routing

    pub fn handle(&self, req: &Request) -> Response {
        let path = req.path.trim_start_matches('/').to_string();
        let method = req.method.as_str();

        if path.starts_with("api/") || path == "api" {
            return self.api(req, method, &path);
        }
        self.static_file(&path)
    }

    fn api(&self, req: &Request, method: &str, path: &str) -> Response {
        let seg: Vec<&str> = path.trim_start_matches("api/").split('/').collect();
        match (method, seg.as_slice()) {
            ("GET", ["bootstrap"]) => self.api_bootstrap(),
            ("GET", ["status"]) => self.api_status(),
            ("POST", ["rescan"]) => {
                self.spawn_scan(false);
                Response::json(&crate::jobject! {"ok": Json::Bool(true)})
            }
            ("GET", ["albums"]) => self.api_albums(req),
            ("GET", ["albums", id]) => match self.album_detail(id) {
                Some(a) => Response::json(&a),
                None => Response::not_found(),
            },
            ("POST", ["albums", id, "edit"]) => self.api_album_edit(id, req),
            ("GET", ["artists"]) => self.api_artists(),
            ("GET", ["tracks", id]) => match self.api_track(id) {
                Some(t) => Response::json(&t),
                None => Response::not_found(),
            },
            ("POST", ["tracks", id, "favorite"]) => self.api_favorite(id, req),
            ("POST", ["tracks", id, "played"]) => self.api_played(id),
            ("GET", ["stream", id]) => self.api_stream(id, req),
            ("GET", ["cover", id]) => self.api_cover(id),
            ("GET", ["facets"]) => self.api_facets(),
            ("GET", ["languages"]) => Response::json(&Json::Arr(web_library::language_options())),
            ("GET", ["regions"]) => Response::json(&Json::Arr(web_library::region_options())),
            ("GET", ["search"]) => self.api_search(req),
            ("GET", ["recents"]) => self.api_recents(),
            ("GET", ["settings"]) => Response::json(&self.user.lock().unwrap().settings),
            ("PUT", ["settings"]) => self.api_settings(req),
            ("GET", ["playlists"]) => self.api_playlists(),
            ("POST", ["playlists"]) => self.api_playlist_create(req),
            ("PUT", ["playlists", id]) => self.api_playlist_update(id, req),
            ("DELETE", ["playlists", id]) => self.api_playlist_delete(id),
            ("POST", ["playlists", id, "play"]) => self.api_playlist_play(id),
            _ => Response::text(404, "unknown endpoint"),
        }
    }

    fn api_bootstrap(&self) -> Response {
        let lib = self.library.lock().unwrap().clone();
        let user = self.user.lock().unwrap().clone();
        let albums: Vec<Json> = lib.albums.iter().map(|a| self.album_json(a, &lib, &user)).collect();
        let tracks: Vec<Json> = lib.tracks.iter().map(|t| self.track_json(t, &user)).collect();
        let artists = self.artists_json(&lib);
        let (langs, regions, genres) = lib.facet_counts();
        let payload = crate::jobject! {
            "albums": Json::Arr(albums),
            "tracks": Json::Arr(tracks),
            "artists": Json::Arr(artists),
            "facets": facets_json(&langs, &regions, &genres),
            "formats": Json::Arr(lib.format_counts.iter().map(|(k, v)| crate::jobject!{
                "format": Json::str(k.clone()),
                "count": Json::Num(*v as f64)
            }).collect()),
            "stats": crate::jobject!{
                "albums": Json::Num(lib.albums.len() as f64),
                "tracks": Json::Num(lib.tracks.len() as f64),
                "files": Json::Num(lib.file_count as f64),
                "seconds": Json::Num(lib.tracks.iter().map(|t| t.duration_ms).sum::<u64>() as f64 / 1000.0),
                "languages": Json::Num(langs.len() as f64),
                "regions": Json::Num(regions.len() as f64),
                "formats": Json::Num(lib.format_counts.len() as f64),
                "scanned_at": Json::Num(lib.scanned_at as f64)
            },
            "settings": user.settings.clone(),
            "overrides": overrides_json(&user.overrides),
            "favorites": Json::Arr(user.favorites.iter().map(|f| Json::str(f.clone())).collect()),
            "play_counts": play_counts_json(&user.play_counts),
            "recents": Json::Arr(user.recents.iter().map(|r| Json::str(r.clone())).collect()),
            "playlists": playlists_json(&user.playlists),
            "scan": self.scan_json(),
            "server": crate::jobject!{
                "started_ms": Json::Num(self.started_ms as f64),
                "version": Json::str(env!("CARGO_PKG_VERSION")),
                "languages": Json::Arr(web_library::language_options()),
                "regions": Json::Arr(web_library::region_options())
            }
        };
        Response::json(&payload)
    }

    fn api_status(&self) -> Response {
        Response::json(&crate::jobject! {
            "scan": self.scan_json(),
            "albums": Json::Num(self.library.lock().unwrap().albums.len() as f64),
            "tracks": Json::Num(self.library.lock().unwrap().tracks.len() as f64)
        })
    }

    fn scan_json(&self) -> Json {
        let s = self.scan.lock().unwrap();
        crate::jobject! {
            "running": Json::Bool(s.running),
            "started_at": Json::Num(s.started_at as f64),
            "finished_at": Json::Num(s.finished_at as f64),
            "files": Json::Num(s.files as f64),
            "changed": Json::Num(s.changed as f64),
            "errors": Json::Num(s.errors as f64),
            "elapsed_ms": Json::Num(s.elapsed_ms as f64),
            "message": Json::str(s.message.clone())
        }
    }

    fn api_albums(&self, req: &Request) -> Response {
        let lib = self.library.lock().unwrap().clone();
        let user = self.user.lock().unwrap().clone();
        let mut albums: Vec<Json> = lib.albums.iter().map(|a| self.album_json(a, &lib, &user)).collect();
        if let Some(sort) = req.query_param("sort") {
            match sort {
                "artist" => albums.sort_by(|a, b| {
                    let ka = a.get("artist").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
                    let kb = b.get("artist").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
                    ka.cmp(&kb)
                }),
                "year" => albums.sort_by(|a, b| {
                    let ya = a.get("year").and_then(|x| x.as_i64()).unwrap_or(0);
                    let yb = b.get("year").and_then(|x| x.as_i64()).unwrap_or(0);
                    yb.cmp(&ya)
                }),
                "recent" => albums.sort_by(|a, b| {
                    let ma = a.get("mtime_ms").and_then(|x| x.as_u64()).unwrap_or(0);
                    let mb = b.get("mtime_ms").and_then(|x| x.as_u64()).unwrap_or(0);
                    mb.cmp(&ma)
                }),
                "plays" => albums.sort_by(|a, b| {
                    let pa = a.get("play_count").and_then(|x| x.as_u64()).unwrap_or(0);
                    let pb = b.get("play_count").and_then(|x| x.as_u64()).unwrap_or(0);
                    pb.cmp(&pa)
                }),
                "title" | _ => albums.sort_by(|a, b| {
                    let ta = a.get("title").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
                    let tb = b.get("title").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
                    ta.cmp(&tb)
                }),
            }
        }
        Response::json(&Json::Arr(albums))
    }

    fn album_detail(&self, id: &str) -> Option<Json> {
        let lib = self.library.lock().unwrap().clone();
        let user = self.user.lock().unwrap().clone();
        let album = lib.album_by_id(id)?.clone();
        let mut out = self.album_json(&album, &lib, &user);
        let tracks: Vec<Json> = lib
            .album_tracks(&album)
            .iter()
            .map(|t| self.track_json(t, &user))
            .collect();
        out.set("tracks", Json::Arr(tracks));
        Some(out)
    }

    fn api_album_edit(&self, id: &str, req: &Request) -> Response {
        let body = match req.body_json() {
            Some(b) => b,
            None => return Response::bad_request("expected json body"),
        };
        {
            let mut user = self.user.lock().unwrap();
            user.overrides.insert(id.to_string(), body.clone());
        }
        {
            let mut lib = self.library.lock().unwrap();
            let overrides = self.user.lock().unwrap().overrides.clone();
            web_library::apply_overrides(&mut lib, &overrides);
        }
        self.save_user();
        self.save_library();
        match self.album_detail(id) {
            Some(a) => Response::json(&a),
            None => Response::not_found(),
        }
    }

    fn api_artists(&self) -> Response {
        let lib = self.library.lock().unwrap().clone();
        Response::json(&Json::Arr(self.artists_json(&lib)))
    }

    fn artists_json(&self, lib: &Library) -> Vec<Json> {
        lib.artists()
            .into_iter()
            .map(|(name, album_ids)| {
                let mut plays = 0u64;
                let mut seconds = 0u64;
                let mut fav = false;
                for id in &album_ids {
                    if let Some(a) = lib.album_by_id(id) {
                        plays += a.play_count;
                        seconds += a.duration_ms / 1000;
                        fav |= a.favorite;
                    }
                }
                crate::jobject! {
                    "name": Json::str(name),
                    "album_ids": Json::Arr(album_ids.iter().map(|a| Json::str(a.clone())).collect()),
                    "albums": Json::Num(album_ids.len() as f64),
                    "seconds": Json::Num(seconds as f64),
                    "play_count": Json::Num(plays as f64),
                    "favorite": Json::Bool(fav)
                }
            })
            .collect()
    }

    fn api_track(&self, id: &str) -> Option<Json> {
        let lib = self.library.lock().unwrap().clone();
        let user = self.user.lock().unwrap().clone();
        let t = lib.track_by_id(id)?;
        Some(self.track_json(t, &user))
    }

    fn track_json(&self, t: &Track, user: &UserData) -> Json {
        crate::jobject! {
            "id": Json::str(t.id.clone()),
            "title": Json::str(t.title.clone()),
            "artist": Json::str(t.artist.clone()),
            "album": Json::str(t.album.clone()),
            "album_id": Json::str(t.album_id.clone()),
            "album_artist": Json::str(t.album_artist.clone()),
            "composer": Json::str(t.composer.clone()),
            "year": match t.year { Some(y) => Json::Num(y as f64), None => Json::Null },
            "track_no": match t.track_no { Some(n) => Json::Num(n as f64), None => Json::Null },
            "disc_no": match t.disc_no { Some(n) => Json::Num(n as f64), None => Json::Null },
            "genre": Json::str(t.genre.clone()),
            "language": Json::str(t.language.clone()),
            "language_name": Json::str(lang::lang_name(&t.language)),
            "language_flag": Json::str(lang::lang_flag(&t.language)),
            "region": Json::str(t.region.clone()),
            "region_name": Json::str(lang::region_name(&t.region)),
            "region_flag": Json::str(lang::region_flag(&t.region)),
            "duration_ms": Json::Num(t.duration_ms as f64),
            "duration": Json::str(util::human_duration(t.duration_ms)),
            "bitrate": Json::Num(t.bitrate as f64),
            "sample_rate": Json::Num(t.sample_rate as f64),
            "format": Json::str(t.format.clone()),
            "file_size": Json::Num(t.file_size as f64),
            "stream_url": Json::str(format!("/api/stream/{}", t.id)),
            "cover_url": Json::str(format!("/api/cover/{}", t.album_id)),
            "favorite": Json::Bool(user.favorites.contains(&t.id)),
            "play_count": Json::Num(user.play_counts.get(&t.id).copied().unwrap_or(0) as f64)
        }
    }

    fn album_json(&self, a: &Album, lib: &Library, user: &UserData) -> Json {
        let tracks = lib.album_tracks(a);
        let mut plays = 0u64;
        let mut favs = 0u64;
        for t in &tracks {
            plays += user.play_counts.get(&t.id).copied().unwrap_or(0);
            if user.favorites.contains(&t.id) {
                favs += 1;
            }
        }
        crate::jobject! {
            "id": Json::str(a.id.clone()),
            "title": Json::str(a.title.clone()),
            "artist": Json::str(a.artist.clone()),
            "year": match a.year { Some(y) => Json::Num(y as f64), None => Json::Null },
            "genre": Json::str(a.genre.clone()),
            "language": Json::str(a.language.clone()),
            "language_name": Json::str(lang::lang_name(&a.language)),
            "language_flag": Json::str(lang::lang_flag(&a.language)),
            "region": Json::str(a.region.clone()),
            "region_name": Json::str(lang::region_name(&a.region)),
            "region_flag": Json::str(lang::region_flag(&a.region)),
            "duration_ms": Json::Num(a.duration_ms as f64),
            "duration": Json::str(util::human_duration(a.duration_ms)),
            "track_count": Json::Num(a.track_count as f64),
            "cover_url": Json::str(format!("/api/cover/{}", a.id)),
            "accent": Json::str(web_library::album_accent(&a.id)),
            "favorite": Json::Bool(favs > 0),
            "favorite_tracks": Json::Num(favs as f64),
            "play_count": Json::Num(plays as f64),
            "mtime_ms": Json::Num(a.mtime_ms as f64),
            "formats": Json::Arr(
                tracks.iter().map(|t| Json::str(t.format.clone())).collect()
            )
        }
    }

    fn api_favorite(&self, id: &str, req: &Request) -> Response {
        let value = req
            .body_json()
            .and_then(|b| b.get("value").and_then(|v| v.as_bool()))
            .unwrap_or(true);
        {
            let mut user = self.user.lock().unwrap();
            user.favorites.retain(|f| f != id);
            if value {
                user.favorites.push(id.to_string());
            }
        }
        self.save_user();
        Response::json(&crate::jobject! {"ok": Json::Bool(true), "value": Json::Bool(value)})
    }

    fn api_played(&self, id: &str) -> Response {
        {
            let mut user = self.user.lock().unwrap();
            *user.play_counts.entry(id.to_string()).or_insert(0) += 1;
            user.recents.retain(|r| r != id);
            user.recents.insert(0, id.to_string());
            user.recents.truncate(60);
        }
        self.save_user();
        Response::json(&crate::jobject! {"ok": Json::Bool(true)})
    }

    fn api_stream(&self, id: &str, req: &Request) -> Response {
        let lib = self.library.lock().unwrap();
        let track = match lib.track_by_id(id) {
            Some(t) => t.clone(),
            None => return Response::not_found(),
        };
        let path = PathBuf::from(&track.path);
        if !path.exists() {
            return Response::not_found();
        }
        Response::audio_file(&path, req.header("range"))
    }

    fn api_cover(&self, id: &str) -> Response {
        let lib = self.library.lock().unwrap();
        let album = match lib.album_by_id(id) {
            Some(a) => a.clone(),
            None => return Response::not_found(),
        };
        if let Some(path) = &album.cover {
            let p = PathBuf::from(path);
            if p.exists() {
                let ct = if album.cover_mime.is_empty() {
                    "image/jpeg"
                } else {
                    &album.cover_mime
                };
                return Response::new(
                    200,
                    Body::File {
                        path: p,
                        start: 0,
                        len: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
                    },
                )
                .header("content-type", ct)
                .header("cache-control", "public, max-age=31536000, immutable");
            }
        }
        let svg = placeholder_cover(&album);
        Response::bytes("image/svg+xml", svg.into_bytes())
            .header("cache-control", "public, max-age=3600")
    }

    fn api_facets(&self) -> Response {
        let lib = self.library.lock().unwrap();
        let (langs, regions, genres) = lib.facet_counts();
        Response::json(&facets_json(&langs, &regions, &genres))
    }

    fn api_search(&self, req: &Request) -> Response {
        let q = req
            .query_param("q")
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if q.is_empty() {
            return Response::json(&crate::jobject! {
                "albums": Json::arr(),
                "tracks": Json::arr()
            });
        }
        let lib = self.library.lock().unwrap().clone();
        let user = self.user.lock().unwrap().clone();
        let mut albums = Vec::new();
        let mut tracks = Vec::new();
        for a in &lib.albums {
            let hay = format!(
                "{} {} {} {} {} {}",
                a.title,
                a.artist,
                a.genre,
                lang::lang_name(&a.language),
                lang::region_name(&a.region),
                a.year.map(|y| y.to_string()).unwrap_or_default()
            )
            .to_lowercase();
            if hay.contains(&q) {
                albums.push(self.album_json(a, &lib, &user));
            }
        }
        for t in &lib.tracks {
            let hay = format!(
                "{} {} {} {} {}",
                t.title, t.artist, t.album, t.genre, t.composer
            )
            .to_lowercase();
            if hay.contains(&q) {
                tracks.push(self.track_json(t, &user));
                if tracks.len() >= 200 {
                    break;
                }
            }
        }
        Response::json(&crate::jobject! {
            "albums": Json::Arr(albums),
            "tracks": Json::Arr(tracks)
        })
    }

    fn api_recents(&self) -> Response {
        let lib = self.library.lock().unwrap().clone();
        let user = self.user.lock().unwrap().clone();
        let mut tracks = Vec::new();
        for id in &user.recents {
            if let Some(t) = lib.track_by_id(id) {
                tracks.push(self.track_json(t, &user));
            }
            if tracks.len() >= 60 {
                break;
            }
        }
        Response::json(&Json::Arr(tracks))
    }

    fn api_settings(&self, req: &Request) -> Response {
        let body = match req.body_json() {
            Some(b) => b,
            None => return Response::bad_request("expected json body"),
        };
        {
            let mut user = self.user.lock().unwrap();
            if let Json::Obj(items) = &body {
                for (k, v) in items {
                    user.settings.set(k, v.clone());
                }
            }
        }
        self.save_user();
        Response::json(&self.user.lock().unwrap().settings)
    }

    fn api_playlists(&self) -> Response {
        let user = self.user.lock().unwrap();
        Response::json(&playlists_json(&user.playlists))
    }

    fn api_playlist_create(&self, req: &Request) -> Response {
        let body = req.body_json().unwrap_or_else(|| crate::jobject! {});
        let name = body
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("New Playlist")
            .to_string();
        let track_ids: Vec<String> = body
            .get("track_ids")
            .and_then(|v| v.as_arr())
            .map(|a| {
                a.iter()
                    .filter_map(|t| t.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let id = util::stable_id(&["playlist", &name, &util::now_millis().to_string()]);
        {
            let mut user = self.user.lock().unwrap();
            user.playlists.push(Playlist {
                id: id.clone(),
                name,
                track_ids,
                accent: web_library::album_accent(&id),
                created_ms: util::now_millis(),
            });
        }
        self.save_user();
        Response::json(&crate::jobject! {"ok": Json::Bool(true), "id": Json::str(id)})
    }

    fn api_playlist_update(&self, id: &str, req: &Request) -> Response {
        let body = match req.body_json() {
            Some(b) => b,
            None => return Response::bad_request("expected json body"),
        };
        {
            let mut user = self.user.lock().unwrap();
            if let Some(p) = user.playlists.iter_mut().find(|p| p.id == id) {
                if let Some(n) = body.get("name").and_then(|v| v.as_str()) {
                    p.name = n.to_string();
                }
                if let Some(ids) = body.get("track_ids").and_then(|v| v.as_arr()) {
                    p.track_ids = ids
                        .iter()
                        .filter_map(|t| t.as_str().map(|s| s.to_string()))
                        .collect();
                }
            }
        }
        self.save_user();
        Response::json(&crate::jobject! {"ok": Json::Bool(true)})
    }

    fn api_playlist_delete(&self, id: &str) -> Response {
        {
            let mut user = self.user.lock().unwrap();
            user.playlists.retain(|p| p.id != id);
        }
        self.save_user();
        Response::json(&crate::jobject! {"ok": Json::Bool(true)})
    }

    fn api_playlist_play(&self, id: &str) -> Response {
        let user = self.user.lock().unwrap();
        let ids: Vec<Json> = user
            .playlists
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.track_ids.iter().map(|t| Json::str(t.clone())).collect())
            .unwrap_or_default();
        Response::json(&Json::Arr(ids))
    }

    // -------------------------------------------------------------- static

    fn static_file(&self, path: &str) -> Response {
        if path.is_empty() {
            return self.serve_index();
        }
        let decoded = util::percent_decode(path);
        let rel = PathBuf::from(&decoded);
        // Prevent path traversal.
        if rel.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
            return Response::empty(403);
        }
        let full = self.web_dir.join(&rel);
        if full.is_file() {
            return Response::file(&full).header("cache-control", "public, max-age=3600");
        }
        // SPA fallback for client-side routes.
        if !rel.extension().is_some() {
            return self.serve_index();
        }
        Response::not_found()
    }

    fn serve_index(&self) -> Response {
        let index = self.web_dir.join("index.html");
        if index.is_file() {
            Response::file(&index)
        } else {
            Response::text(
                200,
                "AETHER core is running.\n\nBuild the web client with `npm run build` \
                 from the repository root, then restart `aether serve`.",
            )
            .header("cache-control", "no-store")
        }
    }
}

fn facets_json(
    langs: &[(String, u64)],
    regions: &[(String, u64)],
    genres: &[(String, u64)],
) -> Json {
    let l: Vec<Json> = langs
        .iter()
        .map(|(code, count)| {
            crate::jobject! {
                "code": Json::str(code.clone()),
                "name": Json::str(lang::lang_name(code)),
                "native": Json::str(lang::lang(code).map(|l| l.native).unwrap_or("")),
                "flag": Json::str(lang::lang_flag(code)),
                "region": Json::str(lang::region_for_lang(code)),
                "count": Json::Num(*count as f64)
            }
        })
        .collect();
    let r: Vec<Json> = regions
        .iter()
        .map(|(key, count)| {
            crate::jobject! {
                "key": Json::str(key.clone()),
                "name": Json::str(lang::region_name(key)),
                "flag": Json::str(lang::region_flag(key)),
                "count": Json::Num(*count as f64)
            }
        })
        .collect();
    let g: Vec<Json> = genres
        .iter()
        .map(|(name, count)| {
            crate::jobject! {
                "name": Json::str(name.clone()),
                "count": Json::Num(*count as f64)
            }
        })
        .collect();
    crate::jobject! {
        "languages": Json::Arr(l),
        "regions": Json::Arr(r),
        "genres": Json::Arr(g)
    }
}

fn overrides_json(map: &HashMap<String, Json>) -> Json {
    Json::Arr(
        map.iter()
            .map(|(k, v)| crate::jobject! {"id": Json::str(k.clone()), "value": v.clone()})
            .collect(),
    )
}

fn play_counts_json(map: &HashMap<String, u64>) -> Json {
    Json::Arr(
        map.iter()
            .map(|(k, v)| crate::jobject! {"id": Json::str(k.clone()), "count": Json::Num(*v as f64)})
            .collect(),
    )
}

fn playlists_json(list: &[Playlist]) -> Json {
    Json::Arr(
        list.iter()
            .map(|p| {
                crate::jobject! {
                    "id": Json::str(p.id.clone()),
                    "name": Json::str(p.name.clone()),
                    "track_ids": Json::Arr(p.track_ids.iter().map(|t| Json::str(t.clone())).collect()),
                    "accent": Json::str(p.accent.clone()),
                    "count": Json::Num(p.track_ids.len() as f64),
                    "created_ms": Json::Num(p.created_ms as f64)
                }
            })
            .collect(),
    )
}

fn load_user(path: &Path) -> Option<UserData> {
    let text = std::fs::read_to_string(path).ok()?;
    let v = crate::json::parse(&text).ok()?;
    let mut user = UserData::default();
    if let Some(s) = v.get("settings") {
        user.settings = s.clone();
    }
    if let Some(o) = v.get("overrides").and_then(|x| x.as_obj()) {
        for (k, val) in o {
            user.overrides.insert(k.clone(), val.clone());
        }
    }
    if let Some(f) = v.get("favorites").and_then(|x| x.as_arr()) {
        user.favorites = f
            .iter()
            .filter_map(|x| x.as_str().map(|s| s.to_string()))
            .collect();
    }
    if let Some(p) = v.get("play_counts").and_then(|x| x.as_obj()) {
        for (k, val) in p {
            if let Some(n) = val.as_u64() {
                user.play_counts.insert(k.clone(), n);
            }
        }
    }
    if let Some(r) = v.get("recents").and_then(|x| x.as_arr()) {
        user.recents = r
            .iter()
            .filter_map(|x| x.as_str().map(|s| s.to_string()))
            .collect();
    }
    if let Some(pl) = v.get("playlists").and_then(|x| x.as_arr()) {
        for p in pl {
            let ids = p
                .get("track_ids")
                .and_then(|x| x.as_arr())
                .map(|a| {
                    a.iter()
                        .filter_map(|t| t.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            user.playlists.push(Playlist {
                id: p
                    .get("id")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                name: p
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or("Playlist")
                    .to_string(),
                track_ids: ids,
                accent: p
                    .get("accent")
                    .and_then(|x| x.as_str())
                    .unwrap_or("hsl(190, 90%, 62%)")
                    .to_string(),
                created_ms: p
                    .get("created_ms")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(0) as u128,
            });
        }
    }
    Some(user)
}

fn save_user(path: &Path, user: &UserData) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut overrides = Vec::new();
    for (k, v) in &user.overrides {
        overrides.push((k.clone(), v.clone()));
    }
    let v = crate::jobject! {
        "settings": user.settings.clone(),
        "overrides": Json::Obj(overrides),
        "favorites": Json::Arr(user.favorites.iter().map(|f| Json::str(f.clone())).collect()),
        "play_counts": Json::Obj(
            user.play_counts
                .iter()
                .map(|(k, n)| (k.clone(), Json::Num(*n as f64)))
                .collect()
        ),
        "recents": Json::Arr(user.recents.iter().map(|r| Json::str(r.clone())).collect()),
        "playlists": playlists_json(&user.playlists)
    };
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, v.to_string())?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn resolve_web_dir(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(p) = explicit {
        return p;
    }
    let candidates = [
        PathBuf::from("web/static"),
        PathBuf::from("web/dist"),
        PathBuf::from("dist"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("web/static"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("web/dist"),
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|x| x.to_path_buf()))
            .map(|p| p.join("web/static"))
            .unwrap_or_default(),
    ];
    for c in candidates.iter() {
        if c.join("index.html").is_file() {
            return c.clone();
        }
    }
    PathBuf::from("web/static")
}

/// A generated gradient cover used when a release has no embedded art.
fn placeholder_cover(album: &Album) -> String {
    let hue = {
        let h = util::stable_id(&[&album.id]);
        u64::from_str_radix(&h[..4], 16).unwrap_or(0) % 360
    };
    let initial = album
        .title
        .chars()
        .find(|c| c.is_alphanumeric())
        .unwrap_or('A')
        .to_uppercase()
        .to_string();
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="640" height="640" viewBox="0 0 640 640">
<defs>
<linearGradient id="g" x1="0" y1="0" x2="1" y2="1">
<stop offset="0" stop-color="hsl({h},95%,62%)"/>
<stop offset="0.55" stop-color="hsl({h2},90%,45%)"/>
<stop offset="1" stop-color="hsl({h3},85%,22%)"/>
</linearGradient>
<radialGradient id="glow" cx="0.28" cy="0.2" r="0.9">
<stop offset="0" stop-color="white" stop-opacity="0.28"/>
<stop offset="1" stop-color="white" stop-opacity="0"/>
</radialGradient>
</defs>
<rect width="640" height="640" fill="url(#g)"/>
<rect width="640" height="640" fill="url(#glow)"/>
<circle cx="520" cy="120" r="150" fill="white" opacity="0.08"/>
<circle cx="120" cy="520" r="190" fill="black" opacity="0.14"/>
<text x="320" y="392" font-family="Inter,Segoe UI,sans-serif" font-size="300" font-weight="800"
fill="white" fill-opacity="0.92" text-anchor="middle">{initial}</text>
</svg>"##,
        h = hue,
        h2 = (hue + 40) % 360,
        h3 = (hue + 300) % 360,
        initial = initial
    )
}
