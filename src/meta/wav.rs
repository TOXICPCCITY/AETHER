//! WAV / RIFF: `fmt ` for format and duration, `LIST/INFO` for tags.

use super::{read_head, Meta};
use std::path::Path;

pub fn read_wav(path: &Path) -> Option<Meta> {
    let mut meta = Meta::default();
    meta.format = "wav".into();

    let len = std::fs::metadata(path).ok()?.len();
    if len > 2 * 1024 * 1024 * 1024 {
        return None;
    }
    let buf = read_head(path, len as usize)?;
    if buf.len() < 12 || &buf[..4] != b"RIFF" || &buf[8..12] != b"WAVE" {
        return None;
    }

    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits = 0u16;
    let mut byte_rate = 0u32;
    let mut data_len = 0u64;

    let mut pos = 12usize;
    while pos + 8 <= buf.len() {
        let id = &buf[pos..pos + 4];
        let size = le32(&buf[pos + 4..pos + 8]) as usize;
        let body = pos + 8;
        let body_end = (body + size).min(buf.len());
        if body_end <= body {
            break;
        }
        match id {
            b"fmt " => {
                if body_end - body >= 16 {
                    channels = le16(&buf[body + 2..body + 4]);
                    sample_rate = le32(&buf[body + 4..body + 8]);
                    byte_rate = le32(&buf[body + 8..body + 12]);
                    bits = le16(&buf[body + 14..body + 16]);
                }
            }
            b"data" => {
                let declared = (len as usize - body) as u64;
                data_len = declared.min(size as u64);
            }
            b"LIST" => {
                if body_end - body >= 4 && &buf[body..body + 4] == b"INFO" {
                    parse_info(&buf[body + 4..body_end], &mut meta);
                }
            }
            b"id3 " | b"ID3 " => {
                if let Some(mut m) = super::id3::parse_id3v2_from_bytes(&buf[body..body_end]) {
                    if meta.title.is_empty() {
                        meta.title = std::mem::take(&mut m.title);
                    }
                    if meta.artist.is_empty() {
                        meta.artist = std::mem::take(&mut m.artist);
                    }
                    if meta.album.is_empty() {
                        meta.album = std::mem::take(&mut m.album);
                    }
                    if meta.genre.is_empty() {
                        meta.genre = std::mem::take(&mut m.genre);
                    }
                    if meta.year.is_none() {
                        meta.year = m.year;
                    }
                    if meta.track_no.is_none() {
                        meta.track_no = m.track_no;
                    }
                }
            }
            _ => {}
        }
        pos = body + size + (size & 1);
    }

    if sample_rate > 0 {
        meta.sample_rate = sample_rate;
        meta.channels = channels;
        meta.bits = bits;
        let bytes = if data_len > 0 {
            data_len
        } else {
            byte_rate as u64
        };
        if byte_rate > 0 {
            meta.duration_ms = bytes * 1000 / byte_rate as u64;
            meta.bitrate_kbps = byte_rate * 8 / 1000;
        }
    }
    let _ = data_len;
    Some(meta)
}

fn parse_info(b: &[u8], meta: &mut Meta) {
    let mut pos = 0usize;
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let size = le32(&b[pos + 4..pos + 8]) as usize;
        let body = pos + 8;
        let body_end = (body + size).min(b.len());
        if body_end <= body {
            break;
        }
        let raw = String::from_utf8_lossy(&b[body..body_end]).into_owned();
        let raw = raw.trim_end_matches('\0').trim().to_string();
        if !raw.is_empty() {
            match id {
                b"INAM" => meta.title = raw,
                b"IART" => meta.artist = raw,
                b"IPRD" => meta.album = raw,
                b"ICRD" => {
                    if meta.year.is_none() {
                        meta.year = super::year_from_str(&raw);
                    }
                }
                b"ITRK" => meta.track_no = raw.parse::<u32>().ok().filter(|n| *n > 0),
                b"IGNR" => meta.genre = raw,
                b"ICMT" => meta.comment = raw,
                b"IPRT" => {
                    if meta.track_no.is_none() {
                        meta.track_no = raw.parse::<u32>().ok().filter(|n| *n > 0);
                    }
                }
                _ => {}
            }
        }
        pos = body + size + (size & 1);
    }
}

fn le16(b: &[u8]) -> u16 {
    (b[0] as u16) | ((b[1] as u16) << 8)
}

fn le32(b: &[u8]) -> u32 {
    (b[0] as u32) | ((b[1] as u32) << 8) | ((b[2] as u32) << 16) | ((b[3] as u32) << 24)
}
