//! Real-time spectrum analysis: Hann-windowed FFT (rustfft) with log-spaced
//! binning into display bars, attack/release smoothing and peak decay.

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

pub const FFT_SIZE: usize = 1024;
pub const BAR_COUNT: usize = 48;

pub struct SpectrumAnalyzer {
    planner: FftPlanner<f32>,
    window: Vec<f32>,
    buffer: Vec<f32>,
    input: Vec<Complex<f32>>,
    bars: Vec<f32>,
    peaks: Vec<f32>,
}

impl SpectrumAnalyzer {
    pub fn new() -> SpectrumAnalyzer {
        let window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| {
                let phase = 2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32;
                0.5 - 0.5 * phase.cos()
            })
            .collect();
        SpectrumAnalyzer {
            planner: FftPlanner::new(),
            window,
            buffer: Vec::with_capacity(FFT_SIZE * 2),
            input: vec![Complex::new(0.0, 0.0); FFT_SIZE],
            bars: vec![0.0; BAR_COUNT],
            peaks: vec![0.0; BAR_COUNT],
        }
    }

    /// Feed mono samples from the audio callback. Returns updated bars when a
    /// full FFT window was analysed, otherwise `None`.
    pub fn push_samples(&mut self, mono: &[f32]) -> Option<Arc<Vec<f32>>> {
        self.buffer.extend_from_slice(mono);
        if self.buffer.len() > FFT_SIZE * 2 {
            let excess = self.buffer.len() - FFT_SIZE;
            self.buffer.drain(..excess);
        }
        if self.buffer.len() < FFT_SIZE {
            return None;
        }
        let plan: Arc<dyn Fft<f32>> = self.planner.plan_fft_forward(FFT_SIZE);
        // Reuse the persistent input buffer (take it out so `update_bars` can
        // borrow `self` mutably); no allocation on the RT path.
        let mut input = std::mem::take(&mut self.input);
        if input.len() < FFT_SIZE {
            input.resize(FFT_SIZE, Complex::new(0.0, 0.0));
        }
        for i in 0..FFT_SIZE {
            let s = self.buffer[self.buffer.len() - FFT_SIZE + i];
            let w = self.window.get(i).copied().unwrap_or(0.0);
            if let Some(slot) = input.get_mut(i) {
                *slot = Complex::new(s * w, 0.0);
            }
        }
        plan.process(&mut input);
        self.update_bars(&input);
        self.input = input;
        // Decay peaks every analysis.
        for p in self.peaks.iter_mut() {
            *p = (*p - 0.012).max(0.0);
        }
        Some(Arc::new(self.bars.clone()))
    }

    fn update_bars(&mut self, spectrum: &[Complex<f32>]) {
        // Log-spaced mapping: bin edges from ~25 Hz to Nyquist over the bars.
        let nyquist_bins = (FFT_SIZE / 2) as f32;
        let min_freq_ratio: f32 = 25.0 / 22050.0;
        for bar in 0..BAR_COUNT {
            let t0 = bar as f32 / BAR_COUNT as f32;
            let t1 = (bar + 1) as f32 / BAR_COUNT as f32;
            let lo = (min_freq_ratio.powf(1.0 - t0) * nyquist_bins).max(1.0);
            let hi = (min_freq_ratio.powf(1.0 - t1) * nyquist_bins).max(lo + 1.0);
            let (lo_i, hi_i) = (lo as usize, (hi.ceil() as usize).min(FFT_SIZE / 2));
            let mut peak = 0.0f32;
            for bin in lo_i..hi_i {
                if let Some(c) = spectrum.get(bin) {
                    peak = peak.max(c.norm());
                }
            }
            // Convert magnitude to a 0..1 display level (roughly perceptual).
            let level = ((peak / (FFT_SIZE as f32 * 0.25)).ln() + 4.5) / 4.5;
            let level = level.clamp(0.0, 1.0);
            let current = self.bars.get(bar).copied().unwrap_or(0.0);
            let smoothed = if level > current {
                level // fast attack
            } else {
                current * 0.82 + level * 0.18 // slow release
            };
            if let Some(slot) = self.bars.get_mut(bar) {
                *slot = smoothed;
            }
            if let Some(p) = self.peaks.get_mut(bar) {
                if smoothed > *p {
                    *p = smoothed;
                }
            }
        }
    }

    pub fn bars(&self) -> &[f32] {
        &self.bars
    }

    pub fn peaks(&self) -> &[f32] {
        &self.peaks
    }
}

impl Default for SpectrumAnalyzer {
    fn default() -> Self {
        SpectrumAnalyzer::new()
    }
}
