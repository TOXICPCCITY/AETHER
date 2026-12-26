//! SQLite library index (rusqlite, bundled). All methods return
//! `Err(String)` instead of panicking so the UI can surface a toast.

use super::model::{Playlist, Track, TrackSource};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

pub struct LibraryDb {
    conn: Connection,
}

const SCHEMA: &str = "
PRAGMA journal_mode=WAL;
PRAGMA synchronous=NORMAL;
CREATE TABLE IF NOT EXISTS tracks (
    id             TEXT PRIMARY KEY,
    path           TEXT NOT NULL DEFAULT '',
    remote_url     TEXT NOT NULL DEFAULT '',
    title          TEXT NOT NULL,
    artist         TEXT NOT NULL DEFAULT '',
    album          TEXT NOT NULL DEFAULT '',
    album_artist   TEXT NOT NULL DEFAULT '',
    genre          TEXT NOT NULL DEFAULT '',
    year           INTEGER NOT NULL DEFAULT 0,
    track_no       INTEGER NOT NULL DEFAULT 0,
    duration_secs  REAL NOT NULL DEFAULT 0,
    sample_rate    INTEGER NOT NULL DEFAULT 0,
    channels       INTEGER NOT NULL DEFAULT 0,
    bitrate_kbps   INTEGER NOT NULL DEFAULT 0,
    cover_path     TEXT,
    replay_gain_db REAL,
    favorite       INTEGER NOT NULL DEFAULT 0,
    play_count     INTEGER NOT NULL DEFAULT 0,
    last_played_ms INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS playlists (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    created_ms INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS playlist_tracks (
    playlist_id TEXT NOT NULL,
    track_id    TEXT NOT NULL,
    position    INTEGER NOT NULL,
    PRIMARY KEY (playlist_id, position)
);
CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist, album, track_no);
";

impl LibraryDb {
    pub fn open(path: &Path) -> Result<LibraryDb, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create data dir {}: {e}", parent.display()))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("cannot open library database: {e}"))?;
        conn.execute_batch(SCHEMA)
            .map_err(|e| format!("cannot initialise library database: {e}"))?;
        Ok(LibraryDb { conn })
    }

    fn map_err(e: rusqlite::Error) -> String {
        format!("library database error: {e}")
    }

    /// Insert or refresh metadata for scanned tracks. Favorite/play stats are
    /// preserved across rescans.
    pub fn upsert_tracks(&mut self, tracks: &[Track]) -> Result<usize, String> {
        let tx = self.conn.transaction().map_err(Self::map_err)?;
        let mut count = 0usize;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO tracks
                     (id, path, remote_url, title, artist, album, album_artist, genre, year,
                      track_no, duration_secs, sample_rate, channels, bitrate_kbps, cover_path,
                      replay_gain_db, favorite, play_count, last_played_ms)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16, ?17, ?18, ?19)
                     ON CONFLICT(id) DO UPDATE SET
                       path=excluded.path, remote_url=excluded.remote_url, title=excluded.title,
                       artist=excluded.artist, album=excluded.album,
                       album_artist=excluded.album_artist, genre=excluded.genre, year=excluded.year,
                       track_no=excluded.track_no, duration_secs=excluded.duration_secs,
                       sample_rate=excluded.sample_rate, channels=excluded.channels,
                       bitrate_kbps=excluded.bitrate_kbps, cover_path=excluded.cover_path,
                       replay_gain_db=excluded.replay_gain_db",
                )
                .map_err(Self::map_err)?;
            for t in tracks {
                let (path, remote) = match &t.source {
                    TrackSource::Local => (t.path.to_string_lossy().into_owned(), String::new()),
                    TrackSource::Remote { webpage, .. } => {
                        (String::new(), webpage.clone())
                    }
                };
                stmt.execute(params![
                    t.id,
                    path,
                    remote,
                    t.title,
                    t.artist,
                    t.album,
                    t.album_artist,
                    t.genre,
                    t.year as i64,
                    t.track_no as i64,
                    t.duration_secs,
                    t.sample_rate as i64,
                    t.channels as i64,
                    t.bitrate_kbps as i64,
                    t.cover_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
                    t.replay_gain_db,
                    t.favorite as i64,
                    t.play_count as i64,
                    t.last_played_ms,
                ])
                .map_err(Self::map_err)?;
                count += 1;
            }
        }
        tx.commit().map_err(Self::map_err)?;
        Ok(count)
    }

    pub fn all_tracks(&self) -> Result<Vec<Track>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, path, remote_url, title, artist, album, album_artist, genre, year,
                        track_no, duration_secs, sample_rate, channels, bitrate_kbps, cover_path,
                        replay_gain_db, favorite, play_count, last_played_ms
                 FROM tracks
                 ORDER BY lower(artist), lower(album), track_no, lower(title)",
            )
            .map_err(Self::map_err)?;
        let rows = stmt
            .query_map([], |row| {
                let id: String = row.get(0)?;
                let path_s: String = row.get(1)?;
                let remote_s: String = row.get(2)?;
                let cover_s: Option<String> = row.get(14)?;
                let replay: Option<f64> = row.get(15)?;
                let fav: i64 = row.get(16)?;
                let plays: i64 = row.get(17)?;
                let last: i64 = row.get(18)?;
                let source = if remote_s.is_empty() {
                    TrackSource::Local
                } else {
                    TrackSource::Remote {
                        webpage: remote_s,
                        cache_path: None,
                    }
                };
                Ok(Track {
                    id,
                    path: PathBuf::from(path_s),
                    title: row.get(3)?,
                    artist: row.get(4)?,
                    album: row.get(5)?,
                    album_artist: row.get(6)?,
                    genre: row.get(7)?,
                    year: row.get::<_, i64>(8)?.max(0) as u32,
                    track_no: row.get::<_, i64>(9)?.max(0) as u32,
                    duration_secs: row.get(10)?,
                    sample_rate: row.get::<_, i64>(11)?.max(0) as u32,
                    channels: row.get::<_, i64>(12)?.max(0) as u16,
                    bitrate_kbps: row.get::<_, i64>(13)?.max(0) as u32,
                    cover_path: cover_s.map(PathBuf::from),
                    replay_gain_db: replay.map(|v| v as f32),
                    favorite: fav != 0,
                    play_count: plays.max(0) as u64,
                    last_played_ms: last,
                    source,
                })
            })
            .map_err(Self::map_err)?;
        let mut out = Vec::new();
        for r in rows {
            match r {
                Ok(t) => out.push(t),
                Err(e) => return Err(Self::map_err(e)),
            }
        }
        Ok(out)
    }

    /// Delete local tracks whose ids are not in `keep_ids` (tracks removed
    /// from disk since the last scan). Remote rows are kept.
    pub fn delete_missing_local(&mut self, keep_ids: &[String]) -> Result<usize, String> {
        let existing = self.all_tracks()?;
        let keep: std::collections::HashSet<&str> =
            keep_ids.iter().map(|s| s.as_str()).collect();
        let stale: Vec<String> = existing
            .iter()
            .filter(|t| t.source == TrackSource::Local && !keep.contains(t.id.as_str()))
            .map(|t| t.id.clone())
            .collect();
        let mut removed = 0usize;
        for id in &stale {
            self.conn
                .execute("DELETE FROM tracks WHERE id = ?1", params![id])
                .map_err(Self::map_err)?;
            removed += 1;
        }
        Ok(removed)
    }

    pub fn set_favorite(&mut self, track_id: &str, favorite: bool) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tracks SET favorite = ?1 WHERE id = ?2",
                params![favorite as i64, track_id],
            )
            .map_err(Self::map_err)?;
        Ok(())
    }

    pub fn record_play(&mut self, track_id: &str, now_ms: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tracks SET play_count = play_count + 1, last_played_ms = ?1 WHERE id = ?2",
                params![now_ms, track_id],
            )
            .map_err(Self::map_err)?;
        Ok(())
    }

    // -- playlists ---------------------------------------------------------

    pub fn list_playlists(&self) -> Result<Vec<Playlist>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, created_ms FROM playlists ORDER BY created_ms")
            .map_err(Self::map_err)?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Playlist {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    track_ids: Vec::new(),
                    created_ms: row.get(2)?,
                })
            })
            .map_err(Self::map_err)?;
        let mut out = Vec::new();
        for r in rows {
            let mut p = r.map_err(Self::map_err)?;
            p.track_ids = self.playlist_track_ids(&p.id)?;
            out.push(p);
        }
        Ok(out)
    }

    pub fn playlist_track_ids(&self, playlist_id: &str) -> Result<Vec<String>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position",
            )
            .map_err(Self::map_err)?;
        let rows = stmt
            .query_map(params![playlist_id], |row| row.get::<_, String>(0))
            .map_err(Self::map_err)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(Self::map_err)?);
        }
        Ok(out)
    }

    pub fn create_playlist(&mut self, name: &str, created_ms: i64) -> Result<Playlist, String> {
        let id = format!("pl-{created_ms}");
        self.conn
            .execute(
                "INSERT INTO playlists (id, name, created_ms) VALUES (?1, ?2, ?3)",
                params![id, name, created_ms],
            )
            .map_err(Self::map_err)?;
        Ok(Playlist {
            id,
            name: name.to_string(),
            track_ids: Vec::new(),
            created_ms,
        })
    }

    pub fn delete_playlist(&mut self, playlist_id: &str) -> Result<(), String> {
        let tx = self.conn.transaction().map_err(Self::map_err)?;
        tx.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1",
            params![playlist_id],
        )
        .map_err(Self::map_err)?;
        tx.execute("DELETE FROM playlists WHERE id = ?1", params![playlist_id])
            .map_err(Self::map_err)?;
        tx.commit().map_err(Self::map_err)
    }

    pub fn set_playlist_tracks(
        &mut self,
        playlist_id: &str,
        track_ids: &[String],
    ) -> Result<(), String> {
        let tx = self.conn.transaction().map_err(Self::map_err)?;
        tx.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1",
            params![playlist_id],
        )
        .map_err(Self::map_err)?;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)",
                )
                .map_err(Self::map_err)?;
            for (i, tid) in track_ids.iter().enumerate() {
                stmt.execute(params![playlist_id, tid, i as i64])
                    .map_err(Self::map_err)?;
            }
        }
        tx.commit().map_err(Self::map_err)
    }
}
