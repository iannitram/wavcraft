//! Audio to Whisper's input (L1.4, L1.5): the document mixed to mono and resampled to 16 kHz in
//! 30-second windows ([`windows`]), and each window as Whisper's 80-bin log-mel frames
//! ([`log_mel`]).
//!
//! [`windows`] streams: each window reads only the source frames it needs (30 s plus the
//! resampler's kernel reach) through [`DocState::read`](crate::doc::DocState::read), never the
//! whole file (I7).

mod filterbank;
mod spectrogram;
mod window;

#[cfg(test)]
mod tests;

/// Whisper's input rate.
pub const SAMPLE_RATE: u32 = 16_000;
/// Samples in one window: 30 s at 16 kHz.
pub const WINDOW_SAMPLES: usize = 480_000;
/// Mel bins per frame.
pub const N_MELS: usize = 80;
/// The STFT's window and FFT length: 25 ms at 16 kHz.
pub const N_FFT: usize = 400;
/// The STFT's hop: 10 ms at 16 kHz.
pub const HOP: usize = 160;
/// Frames in one window's log-mel: 30 s at a 10 ms hop.
pub const MEL_FRAMES: usize = WINDOW_SAMPLES / HOP;

pub use spectrogram::log_mel;
pub use window::{Window, Windows, source_frame, windows};
