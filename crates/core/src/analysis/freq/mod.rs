//! Frequency analysis (roadmap A309-A312): the spectrum of one moment, or the average spectrum of a
//! range, in dB with 0 dB a full-scale sine.
//!
//! - [`spectrum_at`] takes one windowed FFT centred on a frame (audio past either end of the file
//!   counts as silence).
//! - [`scan`] averages the power spectra of windows laid 50 % apart over a range. It reads the
//!   range in chunks of [`BLOCK_FRAMES`](crate::store::BLOCK_FRAMES) and keeps only the overlap
//!   between windows, so memory does not grow with the range; it checks the cancel flag between
//!   chunks and between windows.
//! - Levels: a sine of amplitude 1 that falls on a bin's centre reads 0 dB whatever the window
//!   (the window's gain is divided out). A tone between two bins reads up to the window's
//!   scalloping loss lower in the bin itself (1.4 dB for Hann); [`Spectrum::peak`] interpolates
//!   between bins and so lands within a few tenths of a dB of the tone's real level.
//! - Per channel, plus a mean of the channels' power.

mod scan;
mod spectrum;
mod types;

pub use scan::{scan, scan_with_progress, spectrum_at};
pub use spectrum::{Peak, Spectrum};
pub use types::{FLOOR_DB, FftWindow, FreqError, MAX_FFT, MIN_FFT};
