//! FLAC: STREAMINFO for duration, Vorbis comments for tags, PICTURE blocks
//! for cover art.

use super::{read_head, Cover, Meta};
use std::path::Path;

pub fn read_flac(path: &Path) -> Option<Meta> {
    let mut meta = Meta::default();
    meta.format = "flac".into();

    // Tags live in the metadata blocks at the start; covers can be far in, so
    // read a generous prefix first and extend only when a picture block is
    // announced beyond it.
    let mut buf = read_head(path, 64 * 1024)?;
    let mut pos = 4usize; // skip "fLaC"
    let mut total_samples = 0u64;
    let mut sample_rate = 0u32;
    let mut channels = 0u16;
    let mut bits = 0u16;
    let mut last = false;

    while !last && pos + 4 <= buf.len() {
        let header = buf[pos];
        last = header & 0x80 != 0;
        let block_type = header & 0x7F;
        let len = ((buf[pos + 1] as usize) << 16)
            | ((buf[pos + 2] as usize) << 8)
            | buf[pos + 3] as usize;
        let data_start = pos + 4;
        let data_end = data_start + len;
        if data_end > buf.len() {
            // Large block (usually a picture): extend the buffer.
            let extended = read_head(path, data_end);
            match extended {
                Some(e) => buf = e,
                None => break,
            }
        }
        if data_end > buf.len() {
            break;
        }
        let data = &buf[data_start..data_end];
        match block_type {
            0 => {
                if data.len() >= 18 {
                    sample_rate = ((data[10] as u32) << 12)
                        | ((data[11] as u32) << 4)
                        | ((data[12] as u32) >> 4);
                    channels = (((data[12] >> 1) & 0x07) + 1) as u16;
                    bits = ((((data[12] & 0x01) << 4) | (data[13] >> 4)) + 1) as u16;
                    total_samples = ((data[13] as u64 & 0x0F) << 32)
                        | ((data[14] as u64) << 24)
                        | ((data[15] as u64) << 16)
                        | ((data[16] as u64) << 8)
                        | data[17] as u64;
                }
            }
            4 => apply_vorbis_comments(data, &mut meta),
            6 => {
                if meta.cover.is_none() {
                    if let Some(c) = parse_picture(data) {
                        meta.cover = Some(c);
                    }
                }
            }
            _ => {}
        }
        pos = data_end;
    }

    if sample_rate > 0 {
        meta.duration_ms = total_samples * 1000 / sample_rate as u64;
        meta.sample_rate = sample_rate;
        meta.channels = channels;
        meta.bits = bits;
        if let Ok(m) = std::fs::metadata(path) {
            if meta.duration_ms > 0 {
                meta.bitrate_kbps =
                    (m.len() * 8 / 1000 / meta.duration_ms.max(1)) as u32;
            }
        }
    }
    Some(meta)
}

fn apply_vorbis_comments(data: &[u8], meta: &mut Meta) {
    let mut p = 0usize;
    let vendor_len = read_le32(data, p);
    p += 4 + vendor_len as usize;
    if p + 4 > data.len() {
        return;
    }
    let count = read_le32(data, p);
    p += 4;
    for _ in 0..count {
        if p + 4 > data.len() {
            break;
        }
        let clen = read_le32(data, p) as usize;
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
                _ => {}
            }
        }
    }
}

pub fn parse_picture_public(data: &[u8]) -> Option<Cover> {
    parse_picture(data)
}

fn parse_picture(data: &[u8]) -> Option<Cover> {
    let mut p = 0usize;
    let _pic_type = read_be32(data, p);
    p += 4;
    let mime_len = read_be32(data, p) as usize;
    p += 4;
    if p + mime_len > data.len() {
        return None;
    }
    let mime = String::from_utf8_lossy(&data[p..p + mime_len]).into_owned();
    p += mime_len;
    let desc_len = read_be32(data, p) as usize;
    p += 4 + desc_len;
    p += 16; // width, height, depth, colours
    if p + 4 > data.len() {
        return None;
    }
    let data_len = read_be32(data, p) as usize;
    p += 4;
    if p + data_len > data.len() {
        return None;
    }
    Some(Cover {
        data: data[p..p + data_len].to_vec(),
        mime,
    })
}

fn read_le32(b: &[u8], at: usize) -> u32 {
    if at + 4 > b.len() {
        return 0;
    }
    (b[at] as u32) | ((b[at + 1] as u32) << 8) | ((b[at + 2] as u32) << 16)
        | ((b[at + 3] as u32) << 24)
}

fn read_be32(b: &[u8], at: usize) -> u32 {
    if at + 4 > b.len() {
        return 0;
    }
    ((b[at] as u32) << 24) | ((b[at + 1] as u32) << 16) | ((b[at + 2] as u32) << 8)
        | b[at + 3] as u32
}
