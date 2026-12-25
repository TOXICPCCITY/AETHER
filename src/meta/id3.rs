//! MP3 parsing: ID3v2.3/2.4 tags, ID3v1 fallback, embedded cover art and an
//! accurate frame walk for duration / bitrate / sample rate.

use super::{be_u16, be_u32, syncsafe, Cover, Meta};
use std::io::Read;
use std::path::Path;

const MAX_TAG: u64 = 48 * 1024 * 1024;

pub fn read_mp3(path: &Path) -> Option<Meta> {
    let mut meta = Meta::default();
    meta.format = "mp3".into();

    let head = read_range(path, 0, 10)?;
    let mut tag_end: u64 = 0;

    if &head[..3] == b"ID3" {
        let major = head[3];
        let flags = head[5];
        let size = syncsafe(&head[6..10]) as u64;
        let mut total = 10 + size;
        if flags & 0x10 != 0 {
            total += 10; // footer
        }
        tag_end = total;
        let tag_len = total.min(MAX_TAG) as usize;
        let tag = read_range(path, 0, tag_len as u64).unwrap_or_default();
        parse_id3v2(&tag, major, &mut meta);
    }

    // ID3v1 fallback for anything still missing.
    if meta.title.is_empty() && meta.artist.is_empty() && meta.album.is_empty() {
        if let Some(v1) = read_id3v1(path) {
            if meta.title.is_empty() {
                meta.title = v1.0;
            }
            if meta.artist.is_empty() {
                meta.artist = v1.1;
            }
            if meta.album.is_empty() {
                meta.album = v1.2;
            }
            if meta.year.is_none() {
                meta.year = v1.3;
            }
            if meta.comment.is_empty() {
                meta.comment = v1.4;
            }
            if meta.genre.is_empty() {
                meta.genre = v1.5;
            }
            if meta.track_no.is_none() {
                meta.track_no = v1.6;
            }
        }
    }

    let scan = scan_frames(path, tag_end);
    if let Some(s) = scan {
        meta.duration_ms = s.duration_ms;
        meta.bitrate_kbps = s.bitrate_kbps;
        meta.sample_rate = s.sample_rate;
        meta.channels = s.channels;
    }

    Some(meta)
}

pub fn read_range(path: &Path, start: u64, len: u64) -> Option<Vec<u8>> {
    use std::io::{Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = vec![0u8; len as usize];
    let mut read = 0usize;
    while read < buf.len() {
        match f.read(&mut buf[read..]) {
            Ok(0) => break,
            Ok(n) => read += n,
            Err(_) => break,
        }
    }
    buf.truncate(read);
    Some(buf)
}

/// Parse a raw ID3v2 block (used by WAV `id3 ` chunks and tests).
pub fn parse_id3v2_from_bytes(tag: &[u8]) -> Option<Meta> {
    if tag.len() < 10 || &tag[..3] != b"ID3" {
        return None;
    }
    let mut meta = Meta::default();
    parse_id3v2(tag, tag[3], &mut meta);
    Some(meta)
}

fn parse_id3v2(tag: &[u8], major: u8, meta: &mut Meta) {
    if tag.len() < 10 || &tag[..3] != b"ID3" {
        return;
    }
    let flags = tag[5];
    let mut pos = 10usize;
    if flags & 0x40 != 0 {
        // Extended header: size is syncsafe in 2.4, plain (incl. size) in 2.3.
        if pos + 4 > tag.len() {
            return;
        }
        let ext_size = if major == 4 {
            syncsafe(&tag[pos..pos + 4]) as usize
        } else {
            be_u32(&tag[pos..pos + 4]) as usize
        };
        pos += ext_size.max(6);
    }

    while pos + 10 <= tag.len() {
        let id = &tag[pos..pos + 4];
        if !(id[0].is_ascii_uppercase() || id[0].is_ascii_digit()) {
            break; // padding reached
        }
        let id_str = String::from_utf8_lossy(id).into_owned();
        let (size, header_len) = if major == 4 {
            (syncsafe(&tag[pos + 4..pos + 8]) as usize, 10)
        } else {
            (be_u32(&tag[pos + 4..pos + 8]) as usize, 10)
        };
        if size == 0 && id_str == "OOOO" {
            break;
        }
        let data_start = pos + header_len;
        let data_end = data_start.saturating_add(size);
        if data_end > tag.len() {
            break;
        }
        let data = &tag[data_start..data_end];
        apply_frame(&id_str, data, meta);
        pos = data_end;
        if pos >= tag.len() {
            break;
        }
    }
}

fn apply_frame(id: &str, data: &[u8], meta: &mut Meta) {
    if data.is_empty() {
        return;
    }
    match id {
        "TIT2" | "TT2" => set_text(&mut meta.title, data),
        "TPE1" | "TP1" => set_text(&mut meta.artist, data),
        "TPE2" | "TP2" => set_text(&mut meta.album_artist, data),
        "TALB" | "TAL" => set_text(&mut meta.album, data),
        "TCON" | "TCO" => {
            let raw = decode_text(data);
            let raw = raw.trim().to_string();
            let idx = parse_genre_index(&raw);
            meta.genre = match idx {
                Some(i) => genre_name(i).to_string(),
                None => raw.clone(),
            };
        }
        "TLAN" | "TLA" => set_text(&mut meta.language, data),
        "TCOM" | "TCM" => set_text(&mut meta.composer, data),
        "TRCK" | "TRK" => {
            let raw = decode_text(data);
            let (no, total) = split_number_total(&raw);
            meta.track_no = no;
            meta.track_total = total;
        }
        "TPOS" | "TPA" => {
            let raw = decode_text(data);
            let (no, total) = split_number_total(&raw);
            meta.disc_no = no.or(meta.disc_no);
            if let Some(t) = total {
                let _ = t;
            }
        }
        "TYER" | "TYE" | "TDRC" | "TDA" | "TDAT" | "TIME" => {
            if meta.year.is_none() {
                let raw = decode_text(data);
                meta.year = first_year(&raw);
            }
        }
        "USLT" => {
            if meta.comment.is_empty() || data.len() > 4 {
                if let Some((_, text)) = parse_comment(data, true) {
                    meta.comment = text;
                }
            }
        }
        "COMM" | "COM" => {
            if let Some((desc, text)) = parse_comment(data, false) {
                let d = desc.to_ascii_lowercase();
                if d.contains("region") || d.contains("location") || d.contains("country") {
                    meta.region = text;
                } else if d.contains("language") {
                    meta.language = text;
                } else if meta.comment.is_empty() {
                    meta.comment = text;
                }
            }
        }
        "TXXX" | "TXX" => {
            if let Some((desc, text)) = parse_comment(data, false) {
                let d = desc.to_ascii_lowercase();
                if d.contains("region") || d.contains("location") || d.contains("country") {
                    meta.region = text;
                } else if d.contains("language") || d.contains("lang") {
                    meta.language = text;
                } else if d == "album artist" || d.contains("albumartist") {
                    meta.album_artist = text;
                } else if d.contains("genre") {
                    meta.genre = text;
                }
            }
        }
        "APIC" | "PIC" => {
            if meta.cover.is_none() {
                if let Some(c) = parse_apic(data, id == "PIC") {
                    meta.cover = Some(c);
                }
            }
        }
        _ => {}
    }
}

fn set_text(slot: &mut String, data: &[u8]) {
    if slot.is_empty() {
        let v = decode_text(data);
        if !v.is_empty() {
            *slot = v;
        }
    }
}

/// Decode an ID3 text frame (first byte is the encoding).
pub fn decode_text(data: &[u8]) -> String {
    if data.is_empty() {
        return String::new();
    }
    let enc = data[0];
    let body = &data[1..];
    decode_with(enc, body)
}

fn decode_with(enc: u8, body: &[u8]) -> String {
    match enc {
        0 => body.iter().map(|&b| b as char).collect(),
        1 => decode_utf16_bom(body),
        2 => decode_utf16be(body),
        3 => String::from_utf8_lossy(body).into_owned(),
        _ => String::from_utf8_lossy(body).into_owned(),
    }
}

fn decode_utf16_bom(b: &[u8]) -> String {
    if b.len() < 2 {
        return String::new();
    }
    let le = match (b[0], b[1]) {
        (0xFF, 0xFE) => true,
        (0xFE, 0xFF) => false,
        _ => {
            // No BOM: ID3v2.3 says UTF-16BE, but UTF-16LE is common in the wild.
            return decode_utf16_units(b, true);
        }
    };
    decode_utf16_units(&b[2..], le)
}

fn decode_utf16_units(b: &[u8], le: bool) -> String {
    let mut units = Vec::with_capacity(b.len() / 2);
    let mut i = 0;
    while i + 1 < b.len() {
        let u = if le {
            u16::from_le_bytes([b[i], b[i + 1]])
        } else {
            u16::from_be_bytes([b[i], b[i + 1]])
        };
        units.push(u);
        i += 2;
    }
    let s = String::from_utf16_lossy(&units);
    s.trim_end_matches('\u{0}').to_string()
}

fn decode_utf16be(b: &[u8]) -> String {
    decode_utf16_units(b, false)
}

/// Parse a comment-like frame: encoding, [language], description\0text.
fn parse_comment(data: &[u8], unsync_lyrics: bool) -> Option<(String, String)> {
    if data.is_empty() {
        return None;
    }
    let enc = data[0];
    let mut pos = 1usize;
    if unsync_lyrics {
        pos += 3; // language
    }
    let (desc, rest) = read_zstring(&data[pos..], enc)?;
    let text = match enc {
        1 | 2 => decode_with(enc, rest),
        _ => decode_with(0, rest),
    };
    Some((desc, text))
}

fn read_zstring(buf: &[u8], enc: u8) -> Option<(String, &[u8])> {
    if enc == 1 || enc == 2 {
        let wide = enc == 2;
        let step = if wide { 2 } else { 2 };
        let mut i = 0;
        loop {
            if i + step > buf.len() {
                return None;
            }
            let unit = if wide {
                u16::from_be_bytes([buf[i], buf[i + 1]])
            } else {
                u16::from_le_bytes([buf[i], buf[i + 1]])
            };
            if unit == 0 {
                let desc_bytes = &buf[..i];
                let desc = if wide {
                    decode_utf16_units(desc_bytes, false)
                } else {
                    decode_utf16_units(desc_bytes, true)
                };
                return Some((desc, &buf[i + step..]));
            }
            i += step;
        }
    } else {
        let idx = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        let desc = String::from_utf8_lossy(&buf[..idx]).into_owned();
        Some((desc, &buf[idx + 1..]))
    }
}

fn parse_apic(data: &[u8], v2: bool) -> Option<Cover> {
    if data.is_empty() {
        return None;
    }
    let enc = data[0];
    let mut pos = 1usize;
    let mime: String;
    if v2 {
        // ID3v2.2 PIC: encoding(1) + 3-char format + type(1) + desc + data
        if data.len() < 5 {
            return None;
        }
        let fmt = String::from_utf8_lossy(&data[1..4]).into_owned().to_ascii_lowercase();
        mime = match fmt.as_str() {
            "png" => "image/png".into(),
            "jpg" | "jpeg" => "image/jpeg".into(),
            _ => "image/jpeg".into(),
        };
        pos = 4;
        let (_desc, rest) = read_zstring(&data[pos..], enc)?;
        pos = data.len() - rest.len();
    } else {
        let end = data[pos..].iter().position(|&b| b == 0).map(|i| pos + i)?;
        mime = String::from_utf8_lossy(&data[pos..end]).into_owned();
        pos = end + 1;
        if pos >= data.len() {
            return None;
        }
        pos += 1; // picture type
        let (_desc, rest) = read_zstring(&data[pos..], enc)?;
        pos = data.len() - rest.len();
    }
    let image = data[pos..].to_vec();
    if image.is_empty() {
        return None;
    }
    let mime = if mime.is_empty() || mime == "image/" {
        sniff_image_mime(&image).to_string()
    } else {
        mime
    };
    Some(Cover { data: image, mime })
}

pub fn sniff_image_mime(b: &[u8]) -> &'static str {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if b.starts_with(b"GIF8") {
        "image/gif"
    } else if b.starts_with(b"RIFF") && b.len() > 8 && &b[8..12] == b"WEBP" {
        "image/webp"
    } else if b.starts_with(b"BM") {
        "image/bmp"
    } else {
        "image/jpeg"
    }
}

fn split_number_total(raw: &str) -> (Option<u32>, Option<u32>) {
    let raw = raw.trim();
    if let Some((a, b)) = raw.split_once('/') {
        (
            a.trim().parse::<u32>().ok().filter(|n| *n > 0),
            b.trim().parse::<u32>().ok().filter(|n| *n > 0),
        )
    } else {
        (raw.parse::<u32>().ok().filter(|n| *n > 0), None)
    }
}

fn first_year(raw: &str) -> Option<i32> {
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

fn parse_genre_index(raw: &str) -> Option<u32> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(inner) = t.strip_prefix('(') {
        if let Some(num) = inner.strip_suffix(')') {
            return num.trim().parse::<u32>().ok();
        }
    }
    t.parse::<u32>().ok()
}

pub fn genre_name(idx: u32) -> &'static str {
    const GENRES: &[&str] = &[
        "Blues", "Classic Rock", "Country", "Dance", "Disco", "Funk", "Grunge", "Hip-Hop",
        "Jazz", "Metal", "New Age", "Oldies", "Other", "Pop", "R&B", "Rap", "Reggae", "Rock",
        "Techno", "Industrial", "Alternative", "Ska", "Death Metal", "Pranks", "Soundtrack",
        "Euro-Techno", "Ambient", "Trip-Hop", "Vocal", "Jazz+Funk", "Fusion", "Trance",
        "Classical", "Instrumental", "Acid", "House", "Game", "Sound Clip", "Gospel", "Noise",
        "Alternative Rock", "Bass", "Soul", "Punk", "Space", "Meditative", "Instrumental Pop",
        "Instrumental Rock", "Ethnic", "Gothic", "Darkwave", "Techno-Industrial",
        "Electronic", "Pop-Folk", "Eurodance", "Dream", "Southern Rock", "Comedy", "Cult",
        "Gangsta", "Top 40", "Christian Rap", "Pop/Funk", "Jungle", "Native American",
        "Cabaret", "New Wave", "Psychedelic", "Rave", "Showtunes", "Trailer", "Lo-Fi",
        "Tribal", "Acid Punk", "Acid Jazz", "Polka", "Retro", "Musical", "Rock & Roll",
        "Hard Rock", "Folk", "Folk-Rock", "National Folk", "Swing", "Fast Fusion", "Bebob",
        "Latin", "Revival", "Celtic", "Bluegrass", "Avantgarde", "Gothic Rock",
        "Progressive Rock", "Psychedelic Rock", "Symphonic Rock", "Slow Rock", "Big Band",
        "Chorus", "Easy Listening", "Acoustic", "Humour", "Speech", "Chanson", "Opera",
        "Chamber Music", "Sonata", "Symphony", "Booty Bass", "Primus", "Porn Groove",
        "Satire", "Slow Jam", "Club", "Tango", "Samba", "Folklore", "Ballad",
        "Power Ballad", "Rhythmic Soul", "Freestyle", "Duet", "Punk Rock", "Drum Solo",
        "A Cappella", "Euro-House", "Dance Hall", "Goa", "Drum & Bass", "Club-House",
        "Hardcore", "Terror", "Indie", "BritPop", "Afro-Punk", "Polsk Punk", "Beat",
        "Christian Gangsta Rap", "Heavy Metal", "Black Metal", "Crossover",
        "Contemporary Christian", "Christian Rock", "Merengue", "Salsa",
        "Thrash Metal", "Anime", "Jpop", "Synthpop", "Abstract", "Art Rock", "Basketball",
        "Bakbeat", "Cumbia", "Dunedin Sound", "Eclectic", "Electro", "Electroclash",
        "Emo", "Experimental", "Garage", "Hi-NRG", "Hindi", "Instrumental Hip-Hop",
        "J-Rock", "Jazz Rap", "Knudge", "Lounge", "Math Rock", "New Romantic", "Nu-Breakz",
        "Post-Punk", "Post-Rock", "Psybreaks", "Punk Punk", "Shoegaze", "Space Rock",
        "Trop Rock", "World Music", "Audiobook", "Audio Theatre", "DJ Rock", "EDM",
        "Electroswing", "Garage Rock", "Groove", "Jazz-Funk", "K-Pop", "Lo-Fi Rap",
        "Mumble Rap", "Phonk", "Sleep", "Trap", "Underwater",
    ];
    GENRES.get(idx as usize).copied().unwrap_or("Unknown")
}

// -------------------------------------------------------------- ID3v1

type V1 = (String, String, String, Option<i32>, String, String, Option<u32>);

fn read_id3v1(path: &Path) -> Option<V1> {
    let len = std::fs::metadata(path).ok()?.len();
    if len < 128 {
        return None;
    }
    let tag = read_range(path, len - 128, 128)?;
    if &tag[..3] != b"TAG" {
        return None;
    }
    let s = |a: usize, b: usize| -> String {
        let slice = &tag[a..b];
        let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        String::from_utf8_lossy(&slice[..end])
            .trim()
            .to_string()
    };
    let title = s(3, 33);
    let artist = s(33, 63);
    let album = s(63, 93);
    let year = s(93, 97).parse::<i32>().ok().filter(|y| (1900..=2100).contains(y));
    let comment = s(97, 127);
    let mut track_no = None;
    if tag[125] == 0 && tag[126] != 0 {
        track_no = Some(tag[126] as u32);
    }
    let genre = genre_name(tag[127] as u32);
    Some((title, artist, album, year, comment, genre.to_string(), track_no))
}

// ----------------------------------------------------------- frame walk

pub struct Scan {
    pub duration_ms: u64,
    pub bitrate_kbps: u32,
    pub sample_rate: u32,
    pub channels: u16,
}

/// Walk MPEG audio frames to compute an accurate duration.
pub fn scan_frames(path: &Path, start: u64) -> Option<Scan> {
    use std::io::{BufReader, Read, Seek, SeekFrom};
    let file = std::fs::File::open(path).ok()?;
    let total = file.metadata().ok()?.len();
    let mut reader = BufReader::with_capacity(1 << 20, file);
    reader.seek(SeekFrom::Start(start)).ok()?;

    // Locate the first plausible frame sync.
    let mut scanned = 0u64;
    let first_header;
    loop {
        let mut b = [0u8; 1];
        match reader.read_exact(&mut b) {
            Ok(_) => {}
            Err(_) => return None,
        }
        scanned += 1;
        if scanned > 2_000_000 {
            return None;
        }
        if b[0] != 0xFF {
            continue;
        }
        let mut rest = [0u8; 3];
        if reader.read_exact(&mut rest).is_err() {
            return None;
        }
        scanned += 3;
        if rest[0] & 0xE0 != 0xE0 {
            continue;
        }
        let header = [0xFF, rest[0], rest[1], rest[2]];
        first_header = Some(header);
        break;
    }
    let hdr = first_header?;
    let info = match parse_header(&hdr) {
        Some(i) => i,
        None => return None,
    };

    let mut sample_rate = info.sample_rate;
    let mut channels = info.channels;
    let mut total_samples: u64 = 0;
    let first_bitrate = info.bitrate_kbps;
    let mut bitrate_sum: u64 = 0;
    let mut bitrate_n: u64 = 0;
    let mut frames: u64 = 0;

    // Restart the walk from the first frame we just located.
    reader.seek(SeekFrom::Start(start + scanned - 4)).ok()?;

    let mut pos = start + scanned - 4;
    let limit = total.saturating_sub(128); // ignore ID3v1 trailer
    let mut cur = hdr;
    while pos < limit {
        let info = match parse_header(&cur) {
            Some(i) => i,
            None => break,
        };
        if frames == 0 {
            sample_rate = info.sample_rate;
            channels = info.channels;
        }
        let frame_len = match info.frame_len {
            Some(l) => l,
            None => break,
        };
        if frame_len == 0 || pos + frame_len as u64 > limit + 4096 {
            break;
        }
        // Look for a Xing/VBRI/Info header in the first frames.
        if frames < 4 {
            if let Some(tag) = read_range(path, pos, (frame_len as u64).min(512)) {
                if let Some(count) = find_xing_frames(&tag) {
                    let dur = (count as u64 * info.samples_per_frame as u64 * 1000)
                        / sample_rate.max(1) as u64;
                    return Some(Scan {
                        duration_ms: dur,
                        bitrate_kbps: first_bitrate,
                        sample_rate,
                        channels,
                    });
                }
                if let Some(count) = find_vbri_frames(&tag) {
                    let dur = (count as u64 * info.samples_per_frame as u64 * 1000)
                        / sample_rate.max(1) as u64;
                    return Some(Scan {
                        duration_ms: dur,
                        bitrate_kbps: first_bitrate,
                        sample_rate,
                        channels,
                    });
                }
            }
        }
        total_samples += info.samples_per_frame as u64;
        bitrate_sum += info.bitrate_kbps as u64;
        bitrate_n += 1;
        frames += 1;
        pos += frame_len as u64;
        if pos + 4 > total {
            break;
        }
        // The buffered reader must advance to the next frame as well as the
        // byte offset. Otherwise every iteration re-reads the first header.
        reader.seek(SeekFrom::Start(pos)).ok()?;
        if reader.read_exact(&mut cur).is_err() {
            break;
        }
        // Resync if we lost alignment.
        if !(cur[0] == 0xFF && (cur[1] & 0xE0) == 0xE0) {
            let mut found = false;
            for _ in 0..4096 {
                let mut b = [0u8; 1];
                if reader.read_exact(&mut b).is_err() {
                    break;
                }
                pos += 1;
                if b[0] == 0xFF {
                    let mut rest = [0u8; 3];
                    if reader.read_exact(&mut rest).is_err() {
                        break;
                    }
                    pos += 3;
                    if rest[0] & 0xE0 == 0xE0 {
                        cur = [0xFF, rest[0], rest[1], rest[2]];
                        found = true;
                        break;
                    }
                }
            }
            if !found {
                break;
            }
        }
    }

    if total_samples == 0 || sample_rate == 0 {
        return None;
    }
    let duration_ms = total_samples * 1000 / sample_rate as u64;
    let avg_bitrate = if bitrate_n > 0 {
        (bitrate_sum / bitrate_n) as u32
    } else {
        first_bitrate
    };
    Some(Scan {
        duration_ms,
        bitrate_kbps: avg_bitrate,
        sample_rate,
        channels,
    })
}

struct HeaderInfo {
    sample_rate: u32,
    channels: u16,
    bitrate_kbps: u32,
    samples_per_frame: u32,
    frame_len: Option<u64>,
}

fn parse_header(h: &[u8; 4]) -> Option<HeaderInfo> {
    if h[0] != 0xFF || (h[1] & 0xE0) != 0xE0 {
        return None;
    }
    let version_bits = (h[1] >> 3) & 0x03; // 3=v1, 2=v2, 0=v2.5
    let layer_bits = (h[1] >> 1) & 0x03; // 1=L3, 2=L2, 3=L1
    let bitrate_idx = (h[2] >> 4) & 0x0F;
    let sr_idx = (h[2] >> 2) & 0x03;
    let padding = (h[2] >> 1) & 0x01;
    if bitrate_idx == 0 || bitrate_idx == 15 || sr_idx == 3 {
        return None;
    }
    let (mpeg1, mpeg25) = match version_bits {
        3 => (true, false),
        2 => (false, false),
        0 => (false, true),
        _ => return None,
    };
    let sample_rate = match (mpeg1, sr_idx) {
        (true, 0) => 44100,
        (true, 1) => 48000,
        (true, 2) => 32000,
        (false, 0) => 22050,
        (false, 1) => 24000,
        (false, 2) => 16000,
        _ => return None,
    };
    let _ = mpeg25;
    let bitrate_kbps: u32 = match layer_bits {
        3 => match bitrate_idx {
            // Layer 1
            1 => 32,
            2 => 64,
            3 => 96,
            4 => 128,
            5 => 160,
            6 => 192,
            7 => 224,
            8 => 256,
            9 => 288,
            10 => 320,
            11 => 352,
            12 => 384,
            13 => 416,
            14 => 448,
            _ => return None,
        },
        2 => match bitrate_idx {
            // Layer 2
            1 => 32,
            2 => 48,
            3 => 56,
            4 => 64,
            5 => 80,
            6 => 96,
            7 => 112,
            8 => 128,
            9 => 160,
            10 => 192,
            11 => 224,
            12 => 256,
            13 => 320,
            14 => 384,
            _ => return None,
        },
        _ => {
            // Layer 3
            if mpeg1 {
                match bitrate_idx {
                    1 => 32,
                    2 => 40,
                    3 => 48,
                    4 => 56,
                    5 => 64,
                    6 => 80,
                    7 => 96,
                    8 => 112,
                    9 => 128,
                    10 => 160,
                    11 => 192,
                    12 => 224,
                    13 => 256,
                    14 => 320,
                    _ => return None,
                }
            } else {
                match bitrate_idx {
                    1 => 8,
                    2 => 16,
                    3 => 24,
                    4 => 32,
                    5 => 40,
                    6 => 48,
                    7 => 56,
                    8 => 64,
                    9 => 80,
                    10 => 96,
                    11 => 112,
                    12 => 128,
                    13 => 144,
                    14 => 160,
                    _ => return None,
                }
            }
        }
    };
    let channels = if (h[3] >> 6) == 0x03 { 1 } else { 2 };
    let (samples_per_frame, divisor) = match (layer_bits, mpeg1) {
        (3, _) => (384u32, 4u32),           // Layer 1
        (2, _) => (1152, 144),              // Layer 2
        (_, true) => (1152, 144),           // Layer 3 MPEG1
        (_, false) => (576, 72),            // Layer 3 MPEG2/2.5
    };
    let frame_len = if layer_bits == 3 {
        // Layer 1: 4 * (12 * bitrate / samplerate + padding)
        Some((4 * (12 * bitrate_kbps as u64 * 1000 / sample_rate as u64 + padding as u64)) as u64)
    } else {
        Some(
            (divisor as u64 * bitrate_kbps as u64 * 1000 / sample_rate as u64
                + padding as u64) as u64,
        )
    };
    let _ = samples_per_frame;
    Some(HeaderInfo {
        sample_rate,
        channels,
        bitrate_kbps,
        samples_per_frame,
        frame_len,
    })
}

fn find_xing_frames(b: &[u8]) -> Option<u64> {
    let find = |needle: &[u8]| b.windows(needle.len()).position(|w| w == needle);
    let at = find(b"Xing").or_else(|| find(b"Info"))?;
    let flags = u32::from_be_bytes([
        *b.get(at + 4)?,
        *b.get(at + 5)?,
        *b.get(at + 6)?,
        *b.get(at + 7)?,
    ]) as u64;
    if flags & 0x1 != 0 {
        let p = at + 8;
        let v = u32::from_be_bytes([
            *b.get(p)?,
            *b.get(p + 1)?,
            *b.get(p + 2)?,
            *b.get(p + 3)?,
        ]) as u64;
        if v > 0 {
            return Some(v);
        }
    }
    None
}

fn find_vbri_frames(b: &[u8]) -> Option<u64> {
    let at = b.windows(4).position(|w| w == b"VBRI")?;
    let p = at + 14;
    let v = u32::from_be_bytes([
        *b.get(p)?,
        *b.get(p + 1)?,
        *b.get(p + 2)?,
        *b.get(p + 3)?,
    ]) as u64;
    if v > 0 {
        Some(v)
    } else {
        None
    }
}

#[allow(dead_code)]
fn unused_be_u16(b: &[u8]) -> u32 {
    be_u16(b)
}
