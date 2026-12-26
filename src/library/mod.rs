//! Local library: data model, SQLite index, parallel scanning and search.

pub mod db;
pub mod model;
pub mod scanner;
pub mod search;

pub use db::LibraryDb;
pub use model::{Playlist, Track, TrackSource};
pub use scanner::ScanResult;
