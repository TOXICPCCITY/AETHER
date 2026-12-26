# AETHER

**Made for gamers. Did for gamers.**

AETHER is a glassy-black, gamer-first music player. It now ships as two
front-ends over one Rust core:

- **Native desktop player** (default): a pure-Rust `iced`/wgpu app — zero
  Electron, zero WebView — with a lock-free real-time audio engine
  (symphonia decoding + cpal output + rtrb ring buffer), a 10-band parametric
  EQ, gapless/crossfade playback, a live FFT visualizer, synced lyrics,
  Discord Rich Presence, OS media keys (SMTC/MPRIS), and ad-free online
  streaming via `yt-dlp` / Piped.
- **Web player**: the original dependency-free Rust HTTP server + JSON API
  serving the client in `web/`.

## Desktop player

```bash
cargo run --release                 # native desktop app
cargo run --release -- --library ~/Music
```

Add music folders in **Settings** (or pass `--library` repeatedly); AETHER
scans them in parallel, extracts tags/cover art, and indexes everything in a
SQLite database under your data dir (`$XDG_DATA_HOME/aether` or
`~/.local/share/aether`). Cover thumbnails and streamed audio are cached
under your cache dir.

Highlights:

- **Audio**: FLAC/MP3/AAC/OGG/Opus/WAV/ALAC via symphonia on a dedicated
  decode thread; cpal callback does DSP (10-band peaking EQ, bass shelf,
  preamp, ReplayGain normalize) with zero allocations.
- **Playback**: gapless track promotion, 0–12 s equal-power crossfade,
  shuffle/repeat, seekable streaming downloads (no ads, ever).
- **UI**: pitch-black OLED theme with a cover-derived accent (or pure
  monochrome), frameless window, collapsible sidebar, virtualized track
  lists (50k+ tracks), right-panel queue (drag to reorder) + synced karaoke
  lyrics (local `.lrc` or LRCLIB), command palette (`Ctrl+K`), mini-player.
- **Keys**: `Space` play/pause, `Ctrl+K` palette, `Ctrl+←/→` seek ±10 s,
  `↑/↓` + `Enter` list navigation, `M` mute, `F` like. OS media keys work
  via SMTC/MPRIS; Discord RPC needs your own application ID (Settings →
  Integrations; upload a `cover` asset in the Discord developer portal).

Build deps on Linux: a C compiler plus ALSA development headers
(e.g. `libasound2-dev` on Debian/Ubuntu) for cpal, and
`libwayland-dev`/`libxkbcommon-dev` may be needed by windowing crates.
Install `yt-dlp` for the highest-quality online playback path (Piped
direct-download fallback works without it).

The web-only binary (no desktop deps) still builds with:

```bash
cargo run --release --no-default-features -- serve
```

## Web player (original)

Run it

```bash
cargo build
cargo run -- serve --library ./library
```

Open **http://localhost:3000**. The server binds to `0.0.0.0` by default so it also works in a preview environment.

Useful commands:

```bash
# Choose a different port or data directory
cargo run -- serve --port 8080 --data-dir ~/.local/share/aether

# Add several music roots
cargo run -- serve --library ~/Music --library ~/Downloads/music

# Scan without starting the web server
cargo run -- scan --library ./library

# Print detected paths
cargo run -- info
```

The default data directory is `$XDG_DATA_HOME/aether`, or `~/.local/share/aether`. It contains the library database, user settings/playlists, and cached cover art. Audio files are never modified.

## What is inside

- **Rust core, zero external crates:** hand-written HTTP/1.1 server, JSON parser/writer, library database, metadata parsers, and byte-range audio streaming.
- **Audio formats:** MP3/ID3, FLAC, Ogg Vorbis/Opus, MP4/M4A, and WAV/RIFF. Untagged files still appear with a filename-derived title and generated cover.
- **Global catalogue:** album grouping, artist views, language and region atlases, genre filters, search, favorites, recents, and custom playlists.
- **Player:** play/pause, previous/next, shuffle, repeat, seeking, volume/mute, queue, autoplay, and an optional Web Audio visualizer.
- **Glass cockpit:** six accent colours, three themes, glass opacity, compact/cozy density, and persistent settings.
- **Metadata editing:** correct an album's title, artist, genre, year, language, or region from the album page. Overrides survive later scans.

The web client is plain HTML/CSS/JavaScript in `web/`; the Rust binary serves the built files from `web/static`.

```bash
npm run build       # copy the client into web/static (no npm dependencies)
```

If you launch the binary from another working directory, pass `--web-dir /path/to/AETHER/web/static`.

## Demo library

The repository includes a generator for original, royalty-free demo audio with ID3 tags and generated cover art:

```bash
python3 -m pip install -r scripts/requirements.txt
python3 scripts/seed_library.py --out ./library
```

It creates 20 albums / 80 tracks spanning phonk, synthwave, K-pop, city pop, filmi, reggaetón, afrobeats, Arabic pop, bhangra, and more. The generated `library/` directory is intentionally ignored by Git; regenerate it whenever you want a fresh demo.

## API

The JSON API is available under `/api`:

- `GET /api/bootstrap`, `/api/status`, `/api/albums`, `/api/albums/:id`
- `GET /api/tracks/:id`, `/api/stream/:id`, `/api/cover/:id`
- `GET /api/search?q=...`, `/api/facets`, `/api/languages`, `/api/regions`
- `POST /api/tracks/:id/favorite`, `/api/tracks/:id/played`
- `GET|PUT /api/settings`, `POST /api/rescan`
- `GET|POST /api/playlists`, `PUT|DELETE /api/playlists/:id`

Audio streaming supports `Range` requests and returns `206` responses for seeking.

## Tests

```bash
cargo test
npm run build
```

AETHER is deliberately self-contained: the Rust core does not need a database server, async runtime, or third-party crate registry.
