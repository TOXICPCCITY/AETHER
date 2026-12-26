//! AETHER — a high-performance native desktop music player (iced/wgpu,
//! symphonia + cpal) with the original zero-dependency web server built in.
//!
//! * `aether` / `aether desktop` — the native desktop player (default build,
//!   requires the `desktop` feature which is on by default).
//! * `aether serve` — the dependency-free web server + JSON API in `web/`.
//! * `aether scan` / `aether info` — library maintenance commands.
//!
//! Build the web-only binary with `cargo build --no-default-features`.

// GUI subsystem on Windows: no console window behind the app.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod http;
mod json;
mod lang;
mod meta;
mod server;
mod util;
mod web_library;

#[cfg(feature = "desktop")]
mod app;
#[cfg(feature = "desktop")]
mod audio;
#[cfg(feature = "desktop")]
mod integrations;
#[cfg(feature = "desktop")]
mod library;
#[cfg(feature = "desktop")]
mod ui;

use std::path::PathBuf;

pub struct Config {
    pub host: String,
    pub port: u16,
    pub data_dir: PathBuf,
    pub library_dirs: Vec<PathBuf>,
    pub web_dir: Option<PathBuf>,
}

impl Config {
    pub fn from_args() -> Config {
        let mut host = "0.0.0.0".to_string();
        let mut port: u16 = 3000;
        let mut data_dir = default_data_dir();
        let mut library_dirs: Vec<PathBuf> = Vec::new();
        let mut web_dir: Option<PathBuf> = None;
        let mut i = 1;
        let args: Vec<String> = std::env::args().collect();
        while i < args.len() {
            let a = &args[i];
            let mut next = || -> String {
                i += 1;
                args.get(i).cloned().unwrap_or_default()
            };
            match a.as_str() {
                "--host" => host = next(),
                "--port" => port = next().parse().unwrap_or(3000),
                "--data-dir" => data_dir = PathBuf::from(next()),
                "--library" | "-L" => library_dirs.push(PathBuf::from(next())),
                "--web-dir" => web_dir = Some(PathBuf::from(next())),
                "--help" | "-h" => {
                    println!("{}", usage());
                    std::process::exit(0);
                }
                _ => {}
            }
            i += 1;
        }
        if let Ok(h) = std::env::var("AETHER_HOST") {
            host = h;
        }
        if let Ok(p) = std::env::var("AETHER_PORT") {
            if let Ok(p) = p.parse() {
                port = p;
            }
        }
        if let Ok(d) = std::env::var("AETHER_DATA") {
            data_dir = PathBuf::from(d);
        }
        if let Ok(libs) = std::env::var("AETHER_LIBRARY") {
            for p in libs.split(':').filter(|s| !s.is_empty()) {
                library_dirs.push(PathBuf::from(p));
            }
        }
        if library_dirs.is_empty() {
            let cwd_lib = PathBuf::from("library");
            if cwd_lib.is_dir() {
                library_dirs.push(cwd_lib);
            }
            #[cfg(windows)]
            let home_var = std::env::var_os("USERPROFILE");
            #[cfg(not(windows))]
            let home_var = std::env::var_os("HOME");
            if let Some(home) = home_var {
                let music = PathBuf::from(&home).join("Music");
                if music.is_dir() {
                    library_dirs.push(music);
                }
            }
        }
        Config {
            host,
            port,
            data_dir,
            library_dirs,
            web_dir,
        }
    }
}

pub fn default_data_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(x).join("aether");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("aether");
    }
    PathBuf::from("data")
}

fn usage() -> String {
    concat!(
        "AETHER — native desktop music player (iced/wgpu) + zero-dependency web server\n",
        "\n",
        "Usage:\n",
        "  aether [desktop] [--data-dir DIR] [--library DIR]...\n",
        "  aether serve [--host 0.0.0.0] [--port 3000] [--data-dir DIR] [--library DIR]...\n",
        "  aether scan  [--library DIR]...   scan and index the library, then exit\n",
        "  aether info                        print detected settings and exit\n",
        "\n",
        "With no subcommand, AETHER launches the native desktop player\n",
        "(in --no-default-features builds it falls back to `serve`).\n",
        "\n",
        "Environment:\n",
        "  AETHER_HOST, AETHER_PORT, AETHER_DATA, AETHER_LIBRARY (colon-separated)\n",
    )
    .to_string()
}

#[cfg(feature = "desktop")]
fn run_desktop_or_serve(cfg: Config) {
    if let Err(e) = app::run(cfg) {
        eprintln!("aether: desktop error: {e}");
        std::process::exit(1);
    }
}

#[cfg(not(feature = "desktop"))]
fn run_desktop_or_serve(cfg: Config) {
    run_serve(cfg);
}

fn run_serve(cfg: Config) {
    std::fs::create_dir_all(&cfg.data_dir).ok();
    eprintln!(
        "aether: data dir {}\n  library: {}",
        cfg.data_dir.display(),
        cfg.library_dirs
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let state = server::State::new(cfg);
    state.spawn_scan(false);
    let addr = format!("{}:{}", state.config.host, state.config.port);
    eprintln!("aether: listening on http://{}", addr);
    if let Err(e) = http::serve(&addr, move |req| state.handle(req)) {
        eprintln!("aether: server error: {}", e);
        std::process::exit(1);
    }
}

fn main() {
    let cfg = Config::from_args();
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("");
    match cmd {
        "serve" => run_serve(cfg),
        "desktop" | "app" | "--desktop" | "" => run_desktop_or_serve(cfg),
        "scan" => {
            std::fs::create_dir_all(&cfg.data_dir).ok();
            let state = server::State::new(cfg);
            let stats = state.scan();
            let lib = state.library.lock().unwrap();
            println!(
                "scanned {} files ({} changed, {} errors) into {} albums / {} tracks in {} ms",
                stats.files,
                stats.changed,
                stats.errors,
                lib.albums.len(),
                lib.tracks.len(),
                stats.elapsed_ms
            );
        }
        "info" => {
            println!("data dir:   {}", cfg.data_dir.display());
            for l in &cfg.library_dirs {
                println!("library:    {}", l.display());
            }
            println!("web dir:    {:?}", cfg.web_dir);
        }
        other if other.starts_with("--") => run_desktop_or_serve(cfg),
        other => {
            eprintln!("unknown command {:?}\n\n{}", other, usage());
            std::process::exit(2);
        }
    }
}
