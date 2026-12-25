//! Audio metadata extraction — MP3/ID3, FLAC, Ogg Vorbis/Opus, MP4/M4A, WAV.
//!
//! Everything is parsed directly from the file bytes; no external tag
//! libraries. Embedded cover art is returned to the caller so it can be
//! cached on disk and served by the HTTP layer.

pub mod flac;
pub mod id3;
pub mod mp4;
pub mod ogg;
pub mod wav;

use crate::util;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Cover {
    pub data: Vec<u8>,
    pub mime: String,
}

#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub composer: String,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub track_total: Option<u32>,
    pub disc_no: Option<u32>,
    pub genre: String,
    pub language: String,
    pub region: String,
    pub comment: String,
    pub duration_ms: u64,
    pub bitrate_kbps: u32,
    pub sample_rate: u32,
    pub channels: u16,
    pub bits: u16,
    pub format: String,
    pub cover: Option<Cover>,
}

impl Meta {
    pub fn is_empty(&self) -> bool {
        self.title.is_empty()
            && self.artist.is_empty()
            && self.album.is_empty()
            && self.duration_ms == 0
    }
}

pub fn be_u16(b: &[u8]) -> u32 {
    ((b[0] as u32) << 8) | b[1] as u32
}

pub fn be_u32(b: &[u8]) -> u32 {
    ((b[0] as u32) << 24) | ((b[1] as u32) << 16) | ((b[2] as u32) << 8) | b[3] as u32
}

pub fn be_u64(b: &[u8]) -> u64 {
    let mut v = 0u64;
    for x in b.iter().take(8) {
        v = (v << 8) | *x as u64;
    }
    v
}

pub fn syncsafe(b: &[u8]) -> u32 {
    ((b[0] as u32) << 21) | ((b[1] as u32) << 14) | ((b[2] as u32) << 7) | b[3] as u32
}

/// Pull the first plausible 4-digit year out of a date-ish string.
pub fn year_from_str(raw: &str) -> Option<i32> {
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i + 4 <= bytes.len() {
        if bytes[i].is_ascii_digit()
            && bytes[i + 1].is_ascii_digit()
            && bytes[i + 2].is_ascii_digit()
            && bytes[i + 3].is_ascii_digit()
        {
            if let Ok(y) = raw[i..i + 4].parse::<i32>() {
                if (1900..=2100).contains(&y) {
                    return Some(y);
                }
            }
        }
        i += 1;
    }
    None
}

fn take<'a>(b: &'a [u8], at: usize, n: usize) -> Option<&'a [u8]> {
    if at + n <= b.len() {
        Some(&b[at..at + n])
    } else {
        None
    }
}

/// Read the head of a file (default 64 KiB) for format sniffing.
pub fn read_head(path: &Path, n: usize) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; n];
    let mut read = 0;
    loop {
        match f.read(&mut buf[read..]) {
            Ok(0) => break,
            Ok(k) => {
                read += k;
                if read == n {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    buf.truncate(read);
    Some(buf)
}

/// Detect the container from magic bytes, falling back to the extension.
pub fn detect_format(path: &Path) -> String {
    let ext = util::ext_of(&path.to_string_lossy());
    if let Some(head) = read_head(path, 16) {
        if head.starts_with(b"ID3") || (head.len() >= 2 && head[0] == 0xFF && (head[1] & 0xE0) == 0xE0)
        {
            return "mp3".into();
        }
        if head.starts_with(b"fLaC") {
            return "flac".into();
        }
        if head.starts_with(b"OggS") {
            return "ogg".into();
        }
        if head.starts_with(b"RIFF") {
            return "wav".into();
        }
        if head.len() >= 8 && &head[4..8] == b"ftyp" {
            return "mp4".into();
        }
        if head.starts_with(b"\x30\x26\xB2\x75\x8E\x66\xCF\x11") {
            return "wma".into();
        }
    }
    ext
}

/// Parse metadata for a file. Returns `None` when the file cannot be read.
pub fn read_meta(path: &Path) -> Option<Meta> {
    let format = detect_format(path);
    let mut meta = match format.as_str() {
        "mp3" => id3::read_mp3(path),
        "flac" => flac::read_flac(path),
        "ogg" | "oga" | "opus" => ogg::read_ogg(path),
        "mp4" | "m4a" | "alac" => mp4::read_mp4(path),
        "wav" | "wave" => wav::read_wav(path),
        _ => None,
    }
    .unwrap_or_default();
    if meta.format.is_empty() {
        meta.format = format.clone();
    }
    if meta.is_empty() {
        // Last resort: derive a title from the file name so the library still
        // shows something useful for untagged files.
        if meta.title.is_empty() {
            meta.title = util::base_name(&path.to_string_lossy());
        }
    }
    Some(meta)
}

/// Extract the embedded cover into a cache directory.
pub fn cache_cover(
    data_dir: &Path,
    album_id: &str,
    cover: &Cover,
) -> Option<String> {
    let ext = match cover.mime.as_str() {
        "image/jpeg" | "image/jpg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/bmp" => "bmp",
        _ => return None,
    };
    let dir = data_dir.join("covers");
    std::fs::create_dir_all(&dir).ok()?;
    let out = dir.join(format!("{}.{}", album_id, ext));
    if out.exists() {
        return Some(out.to_string_lossy().into_owned());
    }
    std::fs::write(&out, &cover.data).ok()?;
    Some(out.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_endian() {
        assert_eq!(be_u16(&[0x01, 0x02]), 0x0102);
        assert_eq!(be_u32(&[0x01, 0x02, 0x03, 0x04]), 0x01020304);
        assert_eq!(syncsafe(&[0x00, 0x00, 0x02, 0x00]), 256);
    }
}
