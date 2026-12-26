//! Decoding source: opens a file with symphonia, decodes packets to
//! interleaved stereo f32 and resamples (linear interpolation) to the output
//! device rate. Runs entirely on the dedicated decode thread — no locks are
//! held while decoding.

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::errors::Error as SymphError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Time;
use std::fs::File;
use std::path::Path;

pub struct DecodedSource {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    /// Stereo f32 backlog at `source_rate`, consumed by the resampler.
    pending: Vec<f32>,
    pending_pos: f64,
    scratch: Vec<f32>,
    pub source_rate: u32,
    pub source_channels: usize,
    pub duration_secs: f64,
}

#[derive(Debug)]
pub enum SeekFailure {
    /// The demuxer wants a full reopen before it can seek.
    ResetRequired,
    Message(String),
}

pub fn open_source(path: &Path) -> Result<DecodedSource, String> {
    let file = File::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    let source: Box<dyn MediaSource> = Box::new(file);
    let mss = MediaSourceStream::new(source, Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let reader = symphonia::default::get_probe()
        .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| format!("cannot probe {}: {e}", path.display()))?;

    let track = reader
        .default_track(TrackType::Audio)
        .ok_or_else(|| format!("no audio track in {}", path.display()))?;
    let track_id = track.id;
    let codec_params = match track.codec_params.as_ref() {
        Some(CodecParameters::Audio(params)) => params.clone(),
        _ => return Err(format!("no audio codec parameters in {}", path.display())),
    };
    let duration_secs = track_duration_secs(track);
    let decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&codec_params, &AudioDecoderOptions::default().gapless(true))
        .map_err(|e| format!("cannot create decoder for {}: {e}", path.display()))?;

    Ok(DecodedSource {
        reader,
        decoder,
        track_id,
        pending: Vec::with_capacity(1 << 15),
        pending_pos: 0.0,
        scratch: Vec::new(),
        source_rate: codec_params.sample_rate.unwrap_or(48000),
        source_channels: codec_params.channels.map(|c| c.count()).unwrap_or(2),
        duration_secs,
    })
}

fn track_duration_secs(track: &symphonia::core::formats::Track) -> f64 {
    if let (Some(tb), Some(dur)) = (track.time_base, track.duration) {
        if let Some(t) = tb.calc_duration(dur) {
            let secs = t.as_secs_f64();
            if secs.is_finite() && secs > 0.0 {
                return secs;
            }
        }
    }
    if let (Some(frames), Some(CodecParameters::Audio(params))) = (track.num_frames, track.codec_params.as_ref()) {
        if let Some(rate) = params.sample_rate {
            if rate > 0 {
                return frames as f64 / rate as f64;
            }
        }
    }
    0.0
}

impl DecodedSource {
    pub fn seek_to(&mut self, secs: f64) -> Result<(), SeekFailure> {
        let time = Time::try_from_secs_f64(secs.max(0.0))
            .ok_or_else(|| SeekFailure::Message("invalid seek position".to_string()))?;
        match self.reader.seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time,
                track_id: Some(self.track_id),
            },
        ) {
            Ok(_) => {
                self.decoder.reset();
                self.pending.clear();
                self.pending_pos = 0.0;
                Ok(())
            }
            Err(SymphError::ResetRequired) => Err(SeekFailure::ResetRequired),
            Err(e) => Err(SeekFailure::Message(format!("seek failed: {e}"))),
        }
    }

    /// Fill `out` (interleaved stereo at `target_rate`) with up to
    /// `out.len() / 2` frames. Returns frames written; 0 at EOF.
    pub fn read_into(&mut self, out: &mut [f32], target_rate: u32) -> Result<usize, String> {
        let want_frames = out.len() / 2;
        if want_frames == 0 {
            return Ok(0);
        }
        let mut written = 0usize;
        while written < want_frames {
            // Ensure the pending backlog holds at least one source frame.
            if self.available_frames() == 0 {
                if !self.decode_next_packet()? {
                    break; // EOF
                }
                continue;
            }
            let frames = self.resample_some(&mut out[written * 2..], target_rate);
            if frames == 0 {
                if !self.decode_next_packet()? {
                    break;
                }
            } else {
                written += frames;
            }
        }
        Ok(written)
    }

    fn available_frames(&self) -> usize {
        let total = (self.pending.len() / 2) as f64;
        if self.pending_pos >= total {
            0
        } else {
            (total - self.pending_pos).floor() as usize
        }
    }

    /// Linear-interpolation resample from the pending backlog.
    fn resample_some(&mut self, out: &mut [f32], target_rate: u32) -> usize {
        let src_rate = self.source_rate.max(1) as f64;
        let step = src_rate / target_rate.max(1) as f64;
        let want = out.len() / 2;
        let avail = self.available_frames();
        if avail == 0 {
            return 0;
        }
        let mut n = 0usize;
        while n < want {
            let pos = self.pending_pos;
            let i0 = pos.floor() as usize;
            let frac = (pos - i0 as f64) as f32;
            let base = i0 * 2;
            if base + 3 >= self.pending.len() {
                break;
            }
            let l0 = self.pending[base];
            let r0 = self.pending[base + 1];
            let (l1, r1) = if base + 5 < self.pending.len() {
                (self.pending[base + 4], self.pending[base + 5])
            } else {
                (l0, r0)
            };
            out[n * 2] = l0 + (l1 - l0) * frac;
            out[n * 2 + 1] = r0 + (r1 - r0) * frac;
            self.pending_pos += step;
            n += 1;
        }
        // Compact the backlog once mostly consumed.
        if self.pending_pos >= 8192.0 {
            let consumed_frames = self.pending_pos.floor() as usize;
            let keep_from = consumed_frames * 2;
            if keep_from > 0 && keep_from < self.pending.len() {
                self.pending.drain(..keep_from);
            } else if keep_from >= self.pending.len() {
                self.pending.clear();
            }
            self.pending_pos -= consumed_frames as f64;
        }
        n
    }

    /// Decode the next packet into the backlog. Returns false at EOF.
    fn decode_next_packet(&mut self) -> Result<bool, String> {
        loop {
            let packet = match self.reader.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => {
                    let _ = self.decoder.finalize();
                    return Ok(false);
                }
                Err(SymphError::IoError(e)) => return Err(format!("read error: {e}")),
                Err(e) => return Err(format!("demux error: {e}")),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = decoded.spec().clone();
                    let rate = spec.rate();
                    if rate > 0 {
                        self.source_rate = rate;
                    }
                    let channels = spec.channels().count();
                    if channels > 0 {
                        self.source_channels = channels;
                    }
                    self.scratch.clear();
                    decoded.copy_to_vec_interleaved(&mut self.scratch);
                    let scratch = std::mem::take(&mut self.scratch);
                    self.append_stereo(&scratch, channels);
                    self.scratch = scratch;
                    return Ok(true);
                }
                Err(SymphError::DecodeError(_)) => continue,
                Err(SymphError::IoError(_)) => continue,
                Err(_) => continue,
            }
        }
    }

    fn append_stereo(&mut self, interleaved: &[f32], channels: usize) {
        match channels {
            0 | 1 => {
                for &s in interleaved {
                    self.pending.push(s);
                    self.pending.push(s);
                }
            }
            2 => self.pending.extend_from_slice(interleaved),
            n => {
                for frame in interleaved.chunks_exact(n) {
                    self.pending.push(frame[0]);
                    self.pending.push(frame[1]);
                }
            }
        }
    }
}
