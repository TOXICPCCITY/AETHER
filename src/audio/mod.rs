//! Audio engine: decoding (symphonia), DSP (parametric EQ), FFT analysis and
//! the lock-free real-time output thread (cpal + rtrb).

pub mod dsp;
pub mod engine;
pub mod fft;
pub mod stream;

pub use dsp::EqParams;
pub use engine::AudioEngine;
