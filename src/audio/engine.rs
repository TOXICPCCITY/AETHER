//! Real-time audio engine.
//!
//! Threading model (three threads, no locks on the hot path):
//! * **Decode thread** — owns symphonia sources, resamples to the device rate,
//!   performs gapless promotion and crossfades, pushes f32 into an rtrb ring.
//! * **RT audio callback** (cpal) — pops blocks, applies the DSP chain
//!   (EQ/preamp/ReplayGain/volume), taps the FFT analyzer, converts to the
//!   device sample format. Allocates nothing.
//! * **UI thread** — sends commands over an mpsc channel and reads atomics.

use super::dsp::{DspChain, EqParams};
use super::fft::SpectrumAnalyzer;
use super::stream::{open_source, DecodedSource, SeekFailure};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, SampleFormat, SizedSample, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

const RING_CAPACITY: usize = 1 << 19; // samples (~2.7s stereo @48k)
const BLOCK_FRAMES: usize = 2048;

pub enum EngineCmd {
    Load { path: PathBuf, replay_gain_db: f32, autoplay: bool },
    SetNext { path: Option<PathBuf>, replay_gain_db: f32 },
    Play,
    Pause,
    Stop,
    Seek(f64),
    Shutdown,
}

/// Lock-free EQ parameter snapshot (single-writer seqlock over atomics).
///
/// The UI thread publishes new [`EqParams`] with [`EqSnapshot::store`]; the RT
/// callback reads a consistent copy with [`EqSnapshot::load`] without ever
/// locking or allocating. `generation` is even while the snapshot is stable
/// and odd while the writer is mid-publish; readers retry a bounded number of
/// times and keep their previous parameters if the writer is still active.
pub struct EqSnapshot {
    generation: AtomicU64,
    enabled: AtomicBool,
    replay_gain: AtomicBool,
    preamp_db: AtomicU32,
    bass_boost_db: AtomicU32,
    gains_db: [AtomicU32; 10],
}

impl EqSnapshot {
    fn new(params: &EqParams) -> EqSnapshot {
        EqSnapshot {
            generation: AtomicU64::new(0),
            enabled: AtomicBool::new(params.enabled),
            replay_gain: AtomicBool::new(params.replay_gain),
            preamp_db: AtomicU32::new(params.preamp_db.to_bits()),
            bass_boost_db: AtomicU32::new(params.bass_boost_db.to_bits()),
            gains_db: std::array::from_fn(|i| {
                AtomicU32::new(params.gains_db.get(i).copied().unwrap_or(0.0).to_bits())
            }),
        }
    }

    /// Publish new parameters. Called only from the UI thread.
    pub fn store(&self, params: &EqParams) {
        // Claim the write slot: spin until the generation is even, then CAS it
        // to the odd "writing" value.
        loop {
            let g = self.generation.load(Ordering::SeqCst);
            if g % 2 == 0
                && self
                    .generation
                    .compare_exchange(g, g + 1, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
            {
                break;
            }
            std::hint::spin_loop();
        }
        self.enabled.store(params.enabled, Ordering::Relaxed);
        self.replay_gain.store(params.replay_gain, Ordering::Relaxed);
        self.preamp_db.store(params.preamp_db.to_bits(), Ordering::Relaxed);
        self.bass_boost_db
            .store(params.bass_boost_db.to_bits(), Ordering::Relaxed);
        for (i, slot) in self.gains_db.iter().enumerate() {
            let db = params.gains_db.get(i).copied().unwrap_or(0.0);
            slot.store(db.to_bits(), Ordering::Relaxed);
        }
        // Publish: back to even.
        self.generation.fetch_add(1, Ordering::SeqCst);
    }

    /// Read a consistent snapshot. Returns `None` if a publish is in flight
    /// after a bounded retry budget — the caller keeps its previous params.
    pub fn load(&self) -> Option<EqParams> {
        for _ in 0..8 {
            let g1 = self.generation.load(Ordering::Acquire);
            if g1 % 2 == 1 {
                std::hint::spin_loop();
                continue;
            }
            let enabled = self.enabled.load(Ordering::Relaxed);
            let replay_gain = self.replay_gain.load(Ordering::Relaxed);
            let preamp_db = f32::from_bits(self.preamp_db.load(Ordering::Relaxed));
            let bass_boost_db = f32::from_bits(self.bass_boost_db.load(Ordering::Relaxed));
            let mut gains_db = [0.0f32; 10];
            for (slot, out) in self.gains_db.iter().zip(gains_db.iter_mut()) {
                *out = f32::from_bits(slot.load(Ordering::Relaxed));
            }
            std::sync::atomic::fence(Ordering::Acquire);
            let g2 = self.generation.load(Ordering::Acquire);
            if g1 == g2 {
                return Some(EqParams {
                    enabled,
                    gains_db,
                    preamp_db,
                    bass_boost_db,
                    replay_gain,
                });
            }
        }
        None
    }
}

/// State shared between the UI, decode thread and RT callback.
pub struct Shared {
    pub playing: AtomicBool,
    pub ended: AtomicBool,
    pub has_source: AtomicBool,
    /// Frames consumed by the callback for the current track (seek-adjusted
    /// by the decode thread through `position_override`).
    pub position_frames: AtomicU64,
    pub duration_ms: AtomicU64,
    pub volume_bits: AtomicU32,
    pub muted: AtomicBool,
    pub replay_gain_bits: AtomicI32,
    pub crossfade_ms: AtomicU32,
    pub gapless: AtomicBool,
    /// Bumped by the decode thread to make the callback drain the ring.
    pub seek_epoch: AtomicU64,
    /// `i64::MIN` = none; otherwise the frame position to jump to (lock-free,
    /// checked inside the RT callback). Negative values mean "hold the
    /// position at 0 for that many upcoming frames" — used at gapless /
    /// crossfade promotion while the ring still holds the previous track's
    /// tail, so the reported position never runs ahead of the audible audio.
    pub position_override: AtomicI64,
    pub current_path: Mutex<Option<PathBuf>>,
    pub error: Mutex<Option<String>>,
    pub eq: EqSnapshot,
    pub spectrum: Mutex<Arc<Vec<f32>>>,
}

impl Shared {
    fn new() -> Shared {
        Shared {
            playing: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            has_source: AtomicBool::new(false),
            position_frames: AtomicU64::new(0),
            duration_ms: AtomicU64::new(0),
            volume_bits: AtomicU32::new(0.85f32.to_bits()),
            muted: AtomicBool::new(false),
            replay_gain_bits: AtomicI32::new(0.0f32.to_bits() as i32),
            crossfade_ms: AtomicU32::new(0),
            gapless: AtomicBool::new(true),
            seek_epoch: AtomicU64::new(0),
            position_override: AtomicI64::new(i64::MIN),
            current_path: Mutex::new(None),
            error: Mutex::new(None),
            eq: EqSnapshot::new(&EqParams::default()),
            spectrum: Mutex::new(Arc::new(Vec::new())),
        }
    }

    pub fn set_error(&self, msg: String) {
        if let Ok(mut slot) = self.error.lock() {
            *slot = Some(msg);
        }
    }

    pub fn take_error(&self) -> Option<String> {
        self.error.lock().ok().and_then(|mut s| s.take())
    }

    fn bump_seek(&self, position_override: i64) {
        self.position_override.store(position_override, Ordering::SeqCst);
        self.seek_epoch.fetch_add(1, Ordering::SeqCst);
    }

    pub fn set_position_override(&self, pos: i64) {
        self.position_override.store(pos, Ordering::SeqCst);
    }

    pub fn position_secs(&self, sample_rate: u32) -> f64 {
        let frames = self.position_frames.load(Ordering::Relaxed);
        if sample_rate == 0 {
            0.0
        } else {
            frames as f64 / sample_rate as f64
        }
    }

    pub fn duration_secs(&self) -> f64 {
        self.duration_ms.load(Ordering::Relaxed) as f64 / 1000.0
    }

    pub fn set_duration(&self, secs: f64) {
        let ms = if secs.is_finite() && secs > 0.0 {
            (secs * 1000.0) as u64
        } else {
            0
        };
        self.duration_ms.store(ms, Ordering::Relaxed);
    }
}

pub struct AudioEngine {
    shared: Arc<Shared>,
    cmd_tx: mpsc::Sender<EngineCmd>,
    stream: Option<cpal::Stream>,
    decode_thread: Option<std::thread::JoinHandle<()>>,
    pub sample_rate: u32,
}

impl AudioEngine {
    pub fn new() -> Result<AudioEngine, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "no default audio output device found".to_string())?;
        let supported = device
            .default_output_config()
            .map_err(|e| format!("no default output configuration: {e}"))?;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let sample_rate = config.sample_rate;

        let shared = Arc::new(Shared::new());
        let (producer, consumer) = RingBuffer::<f32>::new(RING_CAPACITY);
        let (cmd_tx, cmd_rx) = mpsc::channel::<EngineCmd>();

        let decode_thread = std::thread::Builder::new()
            .name("aether-decode".to_string())
            .spawn({
                let shared = Arc::clone(&shared);
                move || decode_loop(cmd_rx, producer, Arc::clone(&shared), sample_rate)
            })
            .map_err(|e| format!("cannot start decode thread: {e}"))?;

        let stream = match sample_format {
            SampleFormat::F32 => build_output_stream::<f32>(&device, &config, Arc::clone(&shared), consumer)?,
            SampleFormat::I16 => build_output_stream::<i16>(&device, &config, Arc::clone(&shared), consumer)?,
            SampleFormat::U16 => build_output_stream::<u16>(&device, &config, Arc::clone(&shared), consumer)?,
            SampleFormat::I32 => build_output_stream::<i32>(&device, &config, Arc::clone(&shared), consumer)?,
            SampleFormat::U32 => build_output_stream::<u32>(&device, &config, Arc::clone(&shared), consumer)?,
            SampleFormat::I64 => build_output_stream::<i64>(&device, &config, Arc::clone(&shared), consumer)?,
            SampleFormat::U64 => build_output_stream::<u64>(&device, &config, Arc::clone(&shared), consumer)?,
            SampleFormat::F64 => build_output_stream::<f64>(&device, &config, Arc::clone(&shared), consumer)?,
            SampleFormat::I8 => build_output_stream::<i8>(&device, &config, Arc::clone(&shared), consumer)?,
            SampleFormat::U8 => build_output_stream::<u8>(&device, &config, Arc::clone(&shared), consumer)?,
            SampleFormat::I24 => build_output_stream::<cpal::I24>(&device, &config, Arc::clone(&shared), consumer)?,
            other => return Err(format!("unsupported output sample format: {other:?}")),
        };
        stream
            .play()
            .map_err(|e| format!("cannot start audio stream: {e}"))?;

        Ok(AudioEngine {
            shared,
            cmd_tx,
            stream: Some(stream),
            decode_thread: Some(decode_thread),
            sample_rate,
        })
    }

    pub fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    fn send(&self, cmd: EngineCmd) {
        if self.cmd_tx.send(cmd).is_err() {
            self.shared.set_error("audio decode thread stopped".to_string());
        }
    }

    pub fn load(&self, path: PathBuf, replay_gain_db: f32, autoplay: bool) {
        self.shared.ended.store(false, Ordering::SeqCst);
        self.send(EngineCmd::Load { path, replay_gain_db, autoplay });
    }

    pub fn set_next(&self, path: Option<PathBuf>, replay_gain_db: f32) {
        self.send(EngineCmd::SetNext { path, replay_gain_db });
    }

    pub fn play(&self) {
        self.send(EngineCmd::Play);
    }

    pub fn pause(&self) {
        self.send(EngineCmd::Pause);
    }

    pub fn stop(&self) {
        self.send(EngineCmd::Stop);
    }

    pub fn seek(&self, secs: f64) {
        self.send(EngineCmd::Seek(secs));
    }

    pub fn set_volume(&self, volume: f32) {
        self.shared
            .volume_bits
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Relaxed);
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.shared.volume_bits.load(Ordering::Relaxed))
    }

    pub fn set_eq(&self, eq: EqParams) {
        self.shared.eq.store(&eq);
    }

    pub fn set_crossfade_ms(&self, ms: u32) {
        self.shared.crossfade_ms.store(ms.min(12_000), Ordering::Relaxed);
    }

    pub fn set_gapless(&self, gapless: bool) {
        self.shared.gapless.store(gapless, Ordering::Relaxed);
    }

    /// Snapshot used by the UI tick.
    pub fn snapshot(&self) -> EngineSnapshot {
        EngineSnapshot {
            position_secs: self.shared.position_secs(self.sample_rate),
            duration_secs: self.shared.duration_secs(),
            playing: self.shared.playing.load(Ordering::Relaxed),
            ended: self.shared.ended.swap(false, Ordering::SeqCst),
            has_source: self.shared.has_source.load(Ordering::Relaxed),
            current_path: self.shared.current_path.lock().ok().and_then(|p| p.clone()),
            spectrum: self
                .shared
                .spectrum
                .lock()
                .map(|s| Arc::clone(&*s))
                .unwrap_or_else(|_| Arc::new(Vec::new())),
            error: self.shared.take_error(),
        }
    }
}

pub struct EngineSnapshot {
    pub position_secs: f64,
    pub duration_secs: f64,
    pub playing: bool,
    pub ended: bool,
    pub has_source: bool,
    pub current_path: Option<PathBuf>,
    pub spectrum: Arc<Vec<f32>>,
    pub error: Option<String>,
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(EngineCmd::Shutdown);
        if let Some(handle) = self.decode_thread.take() {
            let _ = handle.join();
        }
        self.stream = None;
    }
}

fn build_output_stream<T>(
    device: &Device,
    config: &StreamConfig,
    shared: Arc<Shared>,
    mut consumer: Consumer<f32>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32> + Send + 'static,
{
    let channels = config.channels as usize;
    let mut dsp = DspChain::new(config.sample_rate);
    let mut analyzer = SpectrumAnalyzer::new();
    let mut chunk: Vec<f32> = vec![0.0; 1024];
    let mut mono: Vec<f32> = Vec::with_capacity(1024);
    let mut seen_epoch: u64 = shared.seek_epoch.load(Ordering::SeqCst);
    // Parameters hoisted out of the frame loop: refreshed once per callback
    // from lock-free atomics, no Mutex, no allocation.
    let mut eq_params = EqParams::default();
    let mut hold_frames: u64 = 0;

    let stream = device
        .build_output_stream(
            config.clone(),
            move |data: &mut [T], _info: &cpal::OutputCallbackInfo| {
                // Refresh lock-free control state once per callback.
                if let Some(params) = shared.eq.load() {
                    eq_params = params;
                }
                let replay_gain_db = f32::from_bits(
                    shared.replay_gain_bits.load(Ordering::Relaxed) as u32,
                );
                let volume = if shared.muted.load(Ordering::Relaxed) {
                    0.0
                } else {
                    f32::from_bits(shared.volume_bits.load(Ordering::Relaxed))
                };
                let out_frames = if channels == 0 { 0 } else { data.len() / channels };
                let mut frame_idx = 0usize;
                while frame_idx < out_frames {
                    // Apply pending seeks/promotions before filling more audio.
                    let epoch = shared.seek_epoch.load(Ordering::SeqCst);
                    if epoch != seen_epoch {
                        seen_epoch = epoch;
                        let mut sink = [0.0f32; 512];
                        while consumer.pop_partial_slice(&mut sink).0.len() > 0 {}
                    }
                    let pos = shared.position_override.swap(i64::MIN, Ordering::SeqCst);
                    if pos != i64::MIN {
                        if pos >= 0 {
                            shared
                                .position_frames
                                .store(pos as u64, Ordering::Relaxed);
                            hold_frames = 0;
                        } else {
                            // Previous track's tail is still buffered; keep the
                            // reported position at 0 until it has been heard.
                            shared.position_frames.store(0, Ordering::Relaxed);
                            hold_frames = (-pos) as u64;
                        }
                    }
                    let want = (out_frames - frame_idx).min(512);
                    let samples = want * 2;
                    if chunk.len() < samples {
                        chunk.resize(samples, 0.0);
                    }
                    let playing = shared.playing.load(Ordering::Relaxed);
                    let mut filled_frames = 0usize;
                    if playing {
                        let got = consumer.pop_partial_slice(&mut chunk[..samples]).0.len();
                        filled_frames = got / 2;
                        if got < samples {
                            for s in &mut chunk[got..samples] {
                                *s = 0.0;
                            }
                        }
                    } else {
                        for s in &mut chunk[..samples] {
                            *s = 0.0;
                        }
                    }

                    if filled_frames > 0 {
                        dsp.process(
                            &mut chunk[..filled_frames * 2],
                            &eq_params,
                            replay_gain_db,
                        );
                        mono.clear();
                        for f in chunk[..filled_frames * 2].chunks_exact(2) {
                            let l = f[0] * volume;
                            let r = f[1] * volume;
                            mono.push((l + r) * 0.5);
                        }
                        if let Some(bars) = analyzer.push_samples(&mono) {
                            // Non-blocking publish: never stall the RT thread on
                            // the UI snapshot lock; the next FFT window follows
                            // ~20ms later.
                            if let Ok(mut slot) = shared.spectrum.try_lock() {
                                *slot = bars;
                            }
                        }
                        let mut audible = filled_frames as u64;
                        if hold_frames > 0 {
                            let skipped = hold_frames.min(audible);
                            hold_frames -= skipped;
                            audible -= skipped;
                        }
                        shared
                            .position_frames
                            .fetch_add(audible, Ordering::Relaxed);
                        // Write processed (volume-applied) samples out.
                        for (i, frame) in chunk[..filled_frames * 2]
                            .chunks_exact(2)
                            .enumerate()
                        {
                            let idx = frame_idx + i;
                            write_frame::<T>(data, idx, channels, frame[0] * volume, frame[1] * volume);
                        }
                    }
                    // Zero-fill the remainder of this chunk.
                    for idx in (frame_idx + filled_frames)..(frame_idx + want) {
                        write_frame::<T>(data, idx, channels, 0.0, 0.0);
                    }
                    frame_idx += want;
                }
            },
            move |err| {
                eprintln!("aether audio stream error: {err}");
            },
            None,
        )
        .map_err(|e| format!("cannot build audio output stream: {e}"))?;
    Ok(stream)
}

#[inline]
fn write_frame<T>(data: &mut [T], frame: usize, channels: usize, l: f32, r: f32)
where
    T: SizedSample + FromSample<f32>,
{
    if channels == 0 {
        return;
    }
    let base = frame * channels;
    for c in 0..channels {
        let value = if channels == 1 {
            (l + r) * 0.5
        } else if c == 0 {
            l
        } else if c == 1 {
            r
        } else {
            0.0
        };
        if let Some(slot) = data.get_mut(base + c) {
            *slot = T::from_sample(value);
        }
    }
}

struct SourceSlot {
    source: DecodedSource,
    path: PathBuf,
    replay_gain_db: f32,
}

fn decode_loop(
    rx: mpsc::Receiver<EngineCmd>,
    mut producer: Producer<f32>,
    shared: Arc<Shared>,
    sample_rate: u32,
) {
    let mut current: Option<SourceSlot> = None;
    let mut next: Option<SourceSlot> = None;
    let mut pushed_frames: u64 = 0; // target-rate frames decoded for `current`
    let mut crossfade_elapsed: u64 = 0; // mixed output frames produced in this crossfade
    let mut crossfade_next_frames: u64 = 0; // frames decoded from `next` during this crossfade
    let mut crossfade_total_frames: u64 = 0; // fade length captured when the crossfade began
    let mut backlog: VecDeque<f32> = VecDeque::with_capacity(BLOCK_FRAMES * 2);
    let mut scratch_a: Vec<f32> = Vec::with_capacity(BLOCK_FRAMES * 2);
    let mut scratch_b: Vec<f32> = Vec::with_capacity(BLOCK_FRAMES * 2);
    let mut mixed: Vec<f32> = Vec::with_capacity(BLOCK_FRAMES * 2);

    loop {
        // Drain pending samples into the ring first.
        while !backlog.is_empty() && producer.slots() > 0 {
            let contiguous = backlog.make_contiguous();
            let n = producer.push_partial_slice(contiguous).0.len();
            if n == 0 {
                break;
            }
            backlog.drain(..n);
        }

        let cmd = match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(c) => Some(c),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        if let Some(cmd) = cmd {
            match cmd {
                EngineCmd::Shutdown => break,
                EngineCmd::Load { path, replay_gain_db, autoplay } => {
                    backlog.clear();
                    next = None;
                    match open_source(&path) {
                        Ok(source) => {
                            shared.set_duration(source.duration_secs);
                            set_current_meta(&shared, &path.clone(), replay_gain_db);
                            current = Some(SourceSlot { source, path, replay_gain_db });
                            pushed_frames = 0;
                            crossfade_elapsed = 0;
                            crossfade_next_frames = 0;
                            crossfade_total_frames = 0;
                            shared.bump_seek(0);
                            if autoplay {
                                shared.playing.store(true, Ordering::SeqCst);
                            }
                            shared.ended.store(false, Ordering::SeqCst);
                        }
                        Err(e) => {
                            shared.set_error(e);
                            shared.playing.store(false, Ordering::SeqCst);
                            current = None;
                        }
                    }
                    continue;
                }
                EngineCmd::SetNext { path, replay_gain_db } => {
                    next = None;
                    if let Some(p) = path {
                        if let Ok(source) = open_source(&p) {
                            next = Some(SourceSlot { source, path: p, replay_gain_db });
                        }
                    }
                    continue;
                }
                EngineCmd::Play => {
                    shared.playing.store(true, Ordering::SeqCst);
                    shared.ended.store(false, Ordering::SeqCst);
                }
                EngineCmd::Pause => shared.playing.store(false, Ordering::SeqCst),
                EngineCmd::Stop => {
                    shared.playing.store(false, Ordering::SeqCst);
                    shared.bump_seek(0);
                    shared.set_duration(0.0);
                    if let Ok(mut slot) = shared.current_path.lock() {
                        *slot = None;
                    }
                    current = None;
                    next = None;
                    backlog.clear();
                    pushed_frames = 0;
                    crossfade_elapsed = 0;
                    crossfade_next_frames = 0;
                    crossfade_total_frames = 0;
                }
                EngineCmd::Seek(secs) => {
                    if let Some(slot) = current.as_mut() {
                        let target_frames = (secs.max(0.0) * sample_rate as f64) as u64;
                        match slot.source.seek_to(secs) {
                            Ok(()) => {
                                pushed_frames = target_frames;
                                crossfade_elapsed = 0;
                                crossfade_next_frames = 0;
                                crossfade_total_frames = 0;
                                backlog.clear();
                                shared.bump_seek(target_frames as i64);
                            }
                            Err(SeekFailure::ResetRequired) => {
                                // Reopen the same file and seek the fresh source.
                                match open_source(&slot.path.clone()) {
                                    Ok(mut fresh) => {
                                        let _ = fresh.seek_to(secs);
                                        slot.source = fresh;
                                        pushed_frames = target_frames;
                                        crossfade_elapsed = 0;
                                        crossfade_next_frames = 0;
                                        crossfade_total_frames = 0;
                                        backlog.clear();
                                        shared.bump_seek(target_frames as i64);
                                    }
                                    Err(e) => shared.set_error(e),
                                }
                            }
                            Err(SeekFailure::Message(e)) => shared.set_error(e),
                        }
                    }
                }
            }
        }

        if !shared.playing.load(Ordering::SeqCst) || current.is_none() {
            continue;
        }
        if producer.slots() < BLOCK_FRAMES * 2 || !backlog.is_empty() {
            continue;
        }

        let rate = sample_rate as f64;
        let gapless = shared.gapless.load(Ordering::Relaxed);
        let crossfade_frames =
            (shared.crossfade_ms.load(Ordering::Relaxed) as f64 / 1000.0 * rate) as u64;

        // --- crossfade / gapless promotion -------------------------------
        let has_next = gapless && next.is_some();
        let duration_frames = {
            let d = shared.duration_secs();
            if d > 0.0 { (d * rate) as u64 } else { u64::MAX }
        };
        let remaining = duration_frames.saturating_sub(pushed_frames);
        // Stay in crossfade mode once started even if the container duration
        // metadata undershoots the real frame count (remaining hits 0 early).
        if has_next
            && crossfade_frames > 0
            && remaining <= crossfade_frames
            && (remaining > 0 || crossfade_elapsed > 0)
        {
            let (a, b) = {
                let cur = current.as_mut();
                let nxt = next.as_mut();
                match (cur, nxt) {
                    (Some(c), Some(n)) => {
                        let a = decode_block(&mut c.source, &mut scratch_a, sample_rate);
                        let b = decode_block(&mut n.source, &mut scratch_b, sample_rate);
                        (a, b)
                    }
                    _ => (Ok(0), Ok(0)),
                }
            };
            if let Err(e) = &a {
                shared.set_error(e.clone());
                shared.playing.store(false, Ordering::SeqCst);
                continue;
            }
            if let Err(e) = &b {
                shared.set_error(e.clone());
                next = None;
                continue;
            }
            let (a, b) = (a.unwrap_or(0), b.unwrap_or(0));
            if a == 0 && b == 0 {
                continue;
            }
            // Capture the fade length once, from the frames actually left in
            // the outgoing track, so the equal-power curve completes exactly
            // at its EOF instead of stopping short on short tracks.
            if crossfade_elapsed == 0 {
                crossfade_total_frames = remaining.max(1);
            }
            let frames_out = a.max(b);
            mixed.clear();
            let total = crossfade_total_frames.max(1) as f32;
            for i in 0..frames_out {
                let t = ((crossfade_elapsed + i as u64) as f32 / total).clamp(0.0, 1.0);
                let phase = t * std::f32::consts::FRAC_PI_2;
                let g_out = phase.cos();
                let g_in = phase.sin();
                let (l_out, r_out) = frame_at(&scratch_a, i, a);
                let (l_in, r_in) = frame_at(&scratch_b, i, b);
                mixed.push(l_out * g_out + l_in * g_in);
                mixed.push(r_out * g_out + r_in * g_in);
            }
            backlog.extend(mixed.iter().copied());
            pushed_frames += a as u64;
            crossfade_elapsed += frames_out as u64;
            crossfade_next_frames += b as u64;
            if a < BLOCK_FRAMES {
                // Current source exhausted: promote the next one.
                if let Some(new_current) = next.take() {
                    let total_next_frames = crossfade_next_frames;
                    let path = new_current.path.clone();
                    let rg = new_current.replay_gain_db;
                    shared.set_duration(new_current.source.duration_secs);
                    set_current_meta(&shared, &path, rg);
                    current = Some(new_current);
                    pushed_frames = total_next_frames;
                    crossfade_elapsed = 0;
                    crossfade_next_frames = 0;
                    crossfade_total_frames = 0;
                    // Position override: cumulative new-track frames produced
                    // minus mixed frames still buffered (ring + backlog). A
                    // negative result holds the position at 0 in the callback
                    // until the fade tail has been heard.
                    let buffered = (RING_CAPACITY - producer.slots()) as u64 / 2;
                    let backlog_frames = (backlog.len() / 2) as u64;
                    let consumed = total_next_frames as i64
                        - (buffered + backlog_frames) as i64;
                    shared.set_position_override(consumed);
                }
            }
            continue;
        }

        // --- plain decode --------------------------------------------------
        let slot = match current.as_mut() {
            Some(s) => s,
            None => continue,
        };
        match decode_block(&mut slot.source, &mut scratch_a, sample_rate) {
            Ok(0) => {
                // EOF
                if gapless {
                    if let Some(new_current) = next.take() {
                        let path = new_current.path.clone();
                        let rg = new_current.replay_gain_db;
                        shared.set_duration(new_current.source.duration_secs);
                        set_current_meta(&shared, &path, rg);
                        current = Some(new_current);
                        pushed_frames = 0;
                        crossfade_elapsed = 0;
                        crossfade_next_frames = 0;
                        crossfade_total_frames = 0;
                        // New track starts at 0 once the ring drains the old
                        // tail: hold the reported position for exactly the
                        // buffered old-track frames (negative override).
                        let buffered = (RING_CAPACITY - producer.slots()) as u64 / 2
                            + (backlog.len() / 2) as u64;
                        shared.set_position_override(-(buffered as i64));
                    } else {
                        shared.ended.store(true, Ordering::SeqCst);
                        shared.playing.store(false, Ordering::SeqCst);
                    }
                } else {
                    shared.ended.store(true, Ordering::SeqCst);
                    shared.playing.store(false, Ordering::SeqCst);
                }
            }
            Ok(n) => {
                backlog.extend(scratch_a[..n * 2].iter().copied());
                pushed_frames += n as u64;
            }
            Err(e) => {
                shared.set_error(e);
                shared.playing.store(false, Ordering::SeqCst);
            }
        }
    }
}

fn set_current_meta(shared: &Shared, path: &PathBuf, replay_gain_db: f32) {
    if let Ok(mut slot) = shared.current_path.lock() {
        *slot = Some(path.clone());
    }
    shared
        .replay_gain_bits
        .store(replay_gain_db.to_bits() as i32, Ordering::Relaxed);
    shared.has_source.store(true, Ordering::Relaxed);
}

fn decode_block(source: &mut DecodedSource, buf: &mut Vec<f32>, sample_rate: u32) -> Result<usize, String> {
    if buf.len() < BLOCK_FRAMES * 2 {
        buf.resize(BLOCK_FRAMES * 2, 0.0);
    }
    source.read_into(buf, sample_rate)
}

#[inline]
fn frame_at(buf: &[f32], frame: usize, frames: usize) -> (f32, f32) {
    if frame >= frames {
        (0.0, 0.0)
    } else {
        (
            buf.get(frame * 2).copied().unwrap_or(0.0),
            buf.get(frame * 2 + 1).copied().unwrap_or(0.0),
        )
    }
}
