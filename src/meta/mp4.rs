//! MP4 / M4A: atom walk for `moov` → `mdhd` (duration) and
//! `udta/meta/ilst` (tags + cover).

use super::{be_u32, be_u64, read_head, Cover, Meta};
use std::path::Path;

pub fn read_mp4(path: &Path) -> Option<Meta> {
    let mut meta = Meta::default();
    meta.format = "m4a".into();

    // Read the whole file for the atom walk; M4A files are small enough that
    // this stays cheap, and it keeps cover art handling simple.
    let len = std::fs::metadata(path).ok()?.len();
    if len > 512 * 1024 * 1024 {
        return None;
    }
    let buf = read_head(path, len as usize)?;

    let mut timescale = 0u32;
    let mut duration = 0u64;

    walk_atoms(&buf, 0, buf.len(), &mut |atom, start, end| {
        if atom == b"moov" {
            walk_atoms(&buf, start, end, &mut |a, s, e| {
                if a == b"trak" {
                    walk_atoms(&buf, s, e, &mut |b, s2, e2| {
                        if b == b"mdia" {
                            walk_atoms(&buf, s2, e2, &mut |c, s3, e3| {
                                if c == b"mdhd" {
                                    if let Some((ts, dur)) = parse_mdhd(&buf[s3..e3]) {
                                        timescale = ts;
                                        duration = dur;
                                    }
                                }
                                true
                            });
                        }
                        true
                    });
                }
                if a == b"udta" {
                    walk_atoms(&buf, s, e, &mut |b, s2, e2| {
                        if b == b"meta" {
                            walk_atoms(&buf, s2 + 4, e2, &mut |c, s3, e3| {
                                if c == b"ilst" {
                                    parse_ilst(&buf[s3..e3], &mut meta);
                                }
                                true
                            });
                        }
                        true
                    });
                }
                true
            });
        }
        true
    });

    if timescale > 0 && duration > 0 {
        meta.duration_ms = duration * 1000 / timescale as u64;
    }
    if let Ok(m) = std::fs::metadata(path) {
        if meta.duration_ms > 0 {
            meta.bitrate_kbps = (m.len() * 8 / 1000 / meta.duration_ms.max(1)) as u32;
        }
    }
    if let Some(ch) = parse_chan(&buf) {
        meta.channels = ch;
    }
    Some(meta)
}

fn parse_mdhd(b: &[u8]) -> Option<(u32, u64)> {
    if b.len() < 4 {
        return None;
    }
    let version = b[0];
    if version == 1 {
        if b.len() < 32 {
            return None;
        }
        let timescale = be_u32(&b[20..24]);
        let duration = be_u64(&b[24..32]);
        Some((timescale, duration))
    } else {
        if b.len() < 20 {
            return None;
        }
        let timescale = be_u32(&b[12..16]);
        let duration = be_u32(&b[16..20]) as u64;
        Some((timescale, duration))
    }
}

fn parse_chan(b: &[u8]) -> Option<u16> {
    // 'chan' atom: version/flags(4) + mChannelLayout(4) + mChannelBitmap(2) +
    // mNumberChannelDescriptions(2) + first description's mChannelLabel(4)...
    let mut pos = 0usize;
    while pos + 8 <= b.len() {
        let size = be_u32(&b[pos..pos + 4]) as usize;
        if size < 8 {
            break;
        }
        if &b[pos + 4..pos + 8] == b"chan" {
            let count = be_u32(&b[pos + 16..pos + 20]);
            return Some(count as u16);
        }
        pos += size;
    }
    None
}

fn parse_ilst(b: &[u8], meta: &mut Meta) {
    let mut pos = 0usize;
    while pos + 8 <= b.len() {
        let size = be_u32(&b[pos..pos + 4]) as usize;
        if size < 8 || pos + size > b.len() {
            break;
        }
        let name = &b[pos + 4..pos + 8];
        let payload = &b[pos + 8..pos + size];
        apply_ilst(name, payload, meta);
        pos += size;
    }
}

fn find_data_atom(payload: &[u8]) -> Option<&[u8]> {
    let mut pos = 0usize;
    while pos + 8 <= payload.len() {
        let size = be_u32(&payload[pos..pos + 4]) as usize;
        if size < 8 || pos + size > payload.len() {
            return None;
        }
        if &payload[pos + 4..pos + 8] == b"data" {
            if size < 16 {
                return None;
            }
            return Some(&payload[pos + 16..pos + size]);
        }
        pos += size;
    }
    None
}

fn apply_ilst(name: &[u8], payload: &[u8], meta: &mut Meta) {
    let text = |payload: &[u8]| -> String {
        find_data_atom(payload)
            .map(|d| String::from_utf8_lossy(d).into_owned())
            .unwrap_or_default()
    };
    match name {
        b"\xA9nam" => meta.title = text(payload),
        b"\xA9ART" => meta.artist = text(payload),
        b"aART" => {
            if meta.album_artist.is_empty() {
                meta.album_artist = text(payload);
            }
        }
        b"\xA9alb" => meta.album = text(payload),
        b"\xA9gen" | b"gnre" => meta.genre = text(payload),
        b"\xA9day" => {
            if meta.year.is_none() {
                meta.year = super::year_from_str(&text(payload));
            }
        }
        b"\xA9wrt" => meta.composer = text(payload),
        b"cprt" => {
            if meta.comment.is_empty() {
                meta.comment = text(payload);
            }
        }
        b"\xA9cmt" => {
            if meta.comment.is_empty() {
                meta.comment = text(payload);
            }
        }
        b"covr" => {
            if meta.cover.is_none() {
                if let Some(d) = find_data_atom(payload) {
                    let mime = if d.starts_with(&[0xFF, 0xD8, 0xFF]) {
                        "image/jpeg"
                    } else if d.starts_with(&[0x89, b'P', b'N', b'G']) {
                        "image/png"
                    } else {
                        "image/jpeg"
                    };
                    meta.cover = Some(Cover {
                        data: d.to_vec(),
                        mime: mime.to_string(),
                    });
                }
            }
        }
        b"\xA9trk" | b"trkn" => {
            if let Some(d) = find_data_atom(payload) {
                if d.len() >= 4 {
                    let no = ((d[2] as u32) << 8) | d[3] as u32;
                    let total = if d.len() >= 6 {
                        ((d[4] as u32) << 8) | d[5] as u32
                    } else {
                        0
                    };
                    meta.track_no = Some(no).filter(|n| *n > 0);
                    meta.track_total = Some(total).filter(|n| *n > 0);
                }
            }
        }
        b"disk" => {
            if let Some(d) = find_data_atom(payload) {
                if d.len() >= 4 {
                    let no = ((d[2] as u32) << 8) | d[3] as u32;
                    meta.disc_no = Some(no).filter(|n| *n > 0);
                }
            }
        }
        b"----" => {
            // Freeform: mean, name, data
            let mut pos = 0usize;
            let mut fname = String::new();
            let mut fdata: Option<Vec<u8>> = None;
            while pos + 8 <= payload.len() {
                let size = be_u32(&payload[pos..pos + 4]) as usize;
                if size < 8 || pos + size > payload.len() {
                    break;
                }
                let key = &payload[pos + 4..pos + 8];
                let val = &payload[pos + 8..pos + size];
                if key == b"name" {
                    fname = String::from_utf8_lossy(val).into_owned();
                } else if key == b"data" {
                    fdata = Some(val[8..].to_vec());
                }
                pos += size;
            }
            let lname = fname.to_ascii_lowercase();
            let val = fdata
                .map(|d| String::from_utf8_lossy(&d).into_owned())
                .unwrap_or_default();
            if lname.contains("language") {
                meta.language = val;
            } else if lname.contains("region") || lname.contains("country") {
                meta.region = val;
            }
        }
        _ => {}
    }
}

fn walk_atoms<F>(buf: &[u8], start: usize, end: usize, f: &mut F)
where
    F: FnMut(&[u8; 4], usize, usize) -> bool,
{
    let mut pos = start;
    while pos + 8 <= end {
        let size = be_u32(&buf[pos..pos + 4]) as usize;
        let atom = [
            buf[pos + 4],
            buf[pos + 5],
            buf[pos + 6],
            buf[pos + 7],
        ];
        let (header, content_start) = if size == 1 {
            if pos + 16 > end {
                break;
            }
            (be_u64(&buf[pos + 8..pos + 16]) as usize, pos + 16)
        } else if size == 0 {
            (end - pos, pos + 8)
        } else {
            (size, pos + 8)
        };
        if header < content_start - pos || pos + header > end {
            break;
        }
        let cont = f(&atom, content_start, pos + header);
        if !cont {
            return;
        }
        pos += header;
    }
}
