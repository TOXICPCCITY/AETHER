//! Ogg Vorbis and Opus: identification header for the sample rate, comment
//! header for tags, and the final page granule position for duration.

use super::{read_head, Cover, Meta};
use std::io::Read;
use std::path::Path;

pub fn read_ogg(path: &Path) -> Option<Meta> {
    let mut meta = Meta::default();
    let ext = super::super::util::ext_of(&path.to_string_lossy());
    meta.format = if ext == "opus" { "opus".into() } else { "ogg".into() };

    let head = read_head(path, 64 * 1024)?;
    let mut pos = 0usize;
    let mut sample_rate = 0u32;
    let mut channels = 0u16;
    let mut granule_rate = 0u32;
    let mut pages = 0usize;

    while pos + 27 <= head.len() {
        if &head[pos..pos + 4] != b"OggS" {
            break;
        }
        let header_type = head[pos + 5];
        let page_segments = head[pos + 26] as usize;
        let seg_start = pos + 27;
        let data_start = seg_start + page_segments;
        let payload = page_segment_lengths(&head, seg_start, page_segments);
        let data_end = data_start + payload;
        if data_end > head.len() {
            break;
        }
        let body = &head[data_start..data_end];
        if pages == 0 && (header_type & 0x02) != 0 {
            // Identification header.
            if body.len() >= 16 && (&body[1..8] == b"vorbis" || &body[1..9] == b"OpusHead") {
                if &body[1..8] == b"vorbis" {
                    channels = body[11] as u16;
                    sample_rate = le32(&body[12..16]);
                    granule_rate = sample_rate;
                } else {
                    channels = body[9] as u16;
                    sample_rate = 48000;
                    granule_rate = 48000;
                }
            }
        }
        if body.len() >= 9 && (pages == 1 || pages < 4)
        {
            let is_tags = &body[1..8] == b"vorbis" || &body[1..9] == b"OpusTags";
            if is_tags {
                apply_vorbis_comments(&body[8.min(body.len())..], &mut meta);
            }
        }
        pages += 1;
        pos = data_end;
        if pages > 64 {
            break;
        }
    }

    if let Some(granule) = last_granule(path) {
        if granule > 0 && granule_rate > 0 {
            meta.duration_ms = granule * 1000 / granule_rate as u64;
        }
    } else if sample_rate > 0 {
        if let Ok(m) = std::fs::metadata(path) {
            meta.duration_ms = m.len() * 8 / 1000 / 128;
        }
    }
    meta.sample_rate = sample_rate;
    meta.channels = channels;
    Some(meta)
}

/// Scan the tail of the file for the last Ogg page and return its granule.
fn last_granule(path: &Path) -> Option<u64> {
    let len = std::fs::metadata(path).ok()?.len();
    let want = (len.min(256 * 1024)) as usize;
    let start = len - want as u64;
    use std::io::{Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = vec![0u8; want];
    f.read_exact(&mut buf).ok()?;
    let mut best: Option<u64> = None;
    let mut i = 0;
    while i + 27 <= buf.len() {
        if &buf[i..i + 4] == b"OggS" {
            let granule = le64(&buf[i + 6..i + 14]);
            let segs = buf[i + 26] as usize;
            if i + 27 + segs <= buf.len() {
                best = Some(granule);
                i += 27 + segs;
                continue;
            }
        }
        i += 1;
    }
    best
}

fn page_segment_lengths(buf: &[u8], at: usize, count: usize) -> usize {
    let mut total = 0;
    for i in 0..count {
        if at + i >= buf.len() {
            break;
        }
        total += buf[at + i] as usize;
    }
    total
}

fn apply_vorbis_comments(data: &[u8], meta: &mut Meta) {
    let mut p = 0usize;
    if p + 4 > data.len() {
        return;
    }
    let vendor_len = le32(&data[p..p + 4]) as usize;
    p += 4 + vendor_len;
    if p + 4 > data.len() {
        return;
    }
    let count = le32(&data[p..p + 4]) as usize;
    p += 4;
    for _ in 0..count {
        if p + 4 > data.len() {
            break;
        }
        let clen = le32(&data[p..p + 4]) as usize;
        p += 4;
        if p + clen > data.len() {
            break;
        }
        let raw = String::from_utf8_lossy(&data[p..p + clen]).into_owned();
        p += clen;
        if let Some((k, v)) = raw.split_once('=') {
            let key = k.to_ascii_uppercase();
            let val = v.trim().to_string();
            if val.is_empty() {
                continue;
            }
            match key.as_str() {
                "TITLE" => meta.title = val,
                "ARTIST" => meta.artist = val,
                "ALBUM" => meta.album = val,
                "ALBUMARTIST" | "ALBUM ARTIST" => meta.album_artist = val,
                "GENRE" => meta.genre = val,
                "LANGUAGE" | "LANG" => meta.language = val,
                "REGION" | "LOCATION" | "COUNTRY" => meta.region = val,
                "DATE" | "YEAR" => {
                    if meta.year.is_none() {
                        meta.year = super::year_from_str(&val);
                    }
                }
                "TRACKNUMBER" => meta.track_no = val.parse::<u32>().ok().filter(|n| *n > 0),
                "TRACKTOTAL" | "TOTALTRACKS" => {
                    meta.track_total = val.parse::<u32>().ok().filter(|n| *n > 0)
                }
                "DISCNUMBER" => meta.disc_no = val.parse::<u32>().ok().filter(|n| *n > 0),
                "COMPOSER" => meta.composer = val,
                "COMMENT" | "DESCRIPTION" => {
                    if meta.comment.is_empty() {
                        meta.comment = val;
                    }
                }
                "METADATA_BLOCK_PICTURE" => {
                    if meta.cover.is_none() {
                        if let Some(c) = decode_picture_base64(&val) {
                            meta.cover = Some(c);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// FLAC picture blocks are occasionally embedded in Vorbis comments as base64.
fn decode_picture_base64(b64: &str) -> Option<Cover> {
    let raw = base64_decode(b64.trim())?;
    super::flac::parse_picture_public(&raw)
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut rev = [255u8; 256];
    for (i, c) in TABLE.iter().enumerate() {
        rev[*c as usize] = i as u8;
    }
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u32;
    for ch in s.bytes() {
        if ch == b'=' || ch == b'\n' || ch == b'\r' {
            continue;
        }
        let v = rev[ch as usize];
        if v == 255 {
            return None;
        }
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

fn le32(b: &[u8]) -> u32 {
    (b[0] as u32) | ((b[1] as u32) << 8) | ((b[2] as u32) << 16) | ((b[3] as u32) << 24)
}

fn le64(b: &[u8]) -> u64 {
    let mut v = 0u64;
    for i in 0..8 {
        v |= (b[i] as u64) << (8 * i);
    }
    v
}
