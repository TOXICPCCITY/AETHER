//! Real-time DSP: 10-band parametric EQ, bass boost shelf, preamp and
//! ReplayGain normalization. Coefficients use the RBJ audio-EQ cookbook.
//! The whole chain runs inside the audio callback on interleaved stereo f32.

use serde::{Deserialize, Serialize};

pub const EQ_BANDS_HZ: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
pub const EQ_MIN_DB: f32 = -12.0;
pub const EQ_MAX_DB: f32 = 12.0;

/// User-facing EQ / DSP settings. Persisted in settings.json.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqParams {
    pub enabled: bool,
    pub gains_db: [f32; 10],
    pub preamp_db: f32,
    pub bass_boost_db: f32,
    pub replay_gain: bool,
}

impl Default for EqParams {
    fn default() -> Self {
        EqParams {
            enabled: true,
            gains_db: [0.0; 10],
            preamp_db: 0.0,
            bass_boost_db: 0.0,
            replay_gain: true,
        }
    }
}

impl EqParams {
    pub fn preset(name: &str) -> Option<EqParams> {
        let gains = match name {
            "Flat" => [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            "Bass Boost" => [6.0, 5.0, 4.0, 2.0, 0.0, -1.0, -1.0, 0.0, 0.0, 1.0],
            "Treble Boost" => [0.0, 0.0, -1.0, -1.0, 0.0, 1.0, 2.0, 4.0, 5.0, 6.0],
            "Vocal" => [-2.0, -1.0, 0.0, 2.0, 4.0, 4.0, 3.0, 1.0, 0.0, -1.0],
            "V-Shape" => [5.0, 4.0, 2.0, 0.0, -2.0, -2.0, 0.0, 2.0, 4.0, 5.0],
            "Treble Cut" => [2.0, 1.0, 0.0, 0.0, -1.0, -2.0, -3.0, -4.0, -5.0, -6.0],
            "Bass Cut" => [-6.0, -5.0, -3.0, -1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            "Loudness" => [4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0],
            _ => return None,
        };
        Some(EqParams {
            enabled: true,
            gains_db: gains,
            ..EqParams::default()
        })
    }

    pub const PRESETS: [&str; 8] = [
        "Flat",
        "Bass Boost",
        "Treble Boost",
        "Vocal",
        "V-Shape",
        "Treble Cut",
        "Bass Cut",
        "Loudness",
    ];
}

/// One RBJ biquad (direct-form I), coefficients normalized by a0.
#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Default for Biquad {
    fn default() -> Self {
        Biquad {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }
}

impl Biquad {
    fn peaking(freq: f32, q: f32, gain_db: f32, sample_rate: f32) -> Biquad {
        let a = 10f32.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * freq / sample_rate;
        let cos = w0.cos();
        let sin = w0.sin();
        let alpha = sin / (2.0 * q);
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos;
        let a2 = 1.0 - alpha / a;
        Biquad::normalized(b0, b1, b2, a0, a1, a2)
    }

    fn lowshelf(freq: f32, gain_db: f32, sample_rate: f32) -> Biquad {
        // RBJ low-shelf with shelf slope S=1.
        let a = 10f32.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * freq / sample_rate;
        let cos = w0.cos();
        let sin = w0.sin();
        let alpha = sin / 2.0 * (2.0f32).sqrt();
        let two_root_a_alpha = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) - (a - 1.0) * cos + two_root_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos - two_root_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos + two_root_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos);
        let a2 = (a + 1.0) + (a - 1.0) * cos - two_root_a_alpha;
        Biquad::normalized(b0, b1, b2, a0, a1, a2)
    }

    fn normalized(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Biquad {
        let inv = 1.0 / if a0.abs() < 1e-12 { 1.0 } else { a0 };
        Biquad {
            b0: b0 * inv,
            b1: b1 * inv,
            b2: b2 * inv,
            a1: a1 * inv,
            a2: a2 * inv,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// Stereo DSP chain. Coefficients are rebuilt only when the parameters change,
/// so the steady-state callback cost is 11 biquads per channel per sample.
pub struct DspChain {
    sample_rate: f32,
    bands_l: [Biquad; 10],
    bands_r: [Biquad; 10],
    bass_l: Biquad,
    bass_r: Biquad,
    applied: EqParams,
}

impl DspChain {
    pub fn new(sample_rate: u32) -> DspChain {
        let mut chain = DspChain {
            sample_rate: sample_rate.max(1) as f32,
            bands_l: [Biquad::default(); 10],
            bands_r: [Biquad::default(); 10],
            bass_l: Biquad::default(),
            bass_r: Biquad::default(),
            applied: EqParams {
                enabled: false,
                ..EqParams::default()
            },
        };
        chain.rebuild(&EqParams::default());
        chain
    }

    fn rebuild(&mut self, params: &EqParams) {
        self.applied = params.clone();
        for (i, &freq) in EQ_BANDS_HZ.iter().enumerate() {
            let f = freq.min(self.sample_rate * 0.45);
            let coef = if params.enabled {
                Biquad::peaking(f, 1.41, params.gains_db[i], self.sample_rate)
            } else {
                Biquad::default()
            };
            if let Some(slot) = self.bands_l.get_mut(i) {
                *slot = coef;
            }
            if let Some(slot) = self.bands_r.get_mut(i) {
                *slot = coef;
            }
        }
        let bass = if params.enabled && params.bass_boost_db.abs() > 0.01 {
            Biquad::lowshelf(105.0, params.bass_boost_db, self.sample_rate)
        } else {
            Biquad::default()
        };
        self.bass_l = bass;
        self.bass_r = bass;
    }

    /// Process interleaved stereo in place. `replay_gain_db` is the current
    /// track's ReplayGain value (applied only when enabled in `params`).
    pub fn process(&mut self, interleaved: &mut [f32], params: &EqParams, replay_gain_db: f32) {
        if *params != self.applied {
            self.rebuild(params);
        }
        let mut gain_db = params.preamp_db;
        if params.replay_gain {
            gain_db += replay_gain_db;
        }
        let gain = 10f32.powf(gain_db / 20.0);
        let eq_on = params.enabled;
        for frame in interleaved.chunks_exact_mut(2) {
            let mut l = frame[0] * gain;
            let mut r = frame[1] * gain;
            if eq_on {
                for i in 0..10 {
                    if let Some(b) = self.bands_l.get_mut(i) {
                        l = b.process(l);
                    }
                    if let Some(b) = self.bands_r.get_mut(i) {
                        r = b.process(r);
                    }
                }
                l = self.bass_l.process(l);
                r = self.bass_r.process(r);
            }
            // Linked soft clip: hard limit only, transparent below 0 dBFS.
            frame[0] = l.clamp(-0.999, 0.999);
            frame[1] = r.clamp(-0.999, 0.999);
        }
    }
}
