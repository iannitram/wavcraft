//! Configuration constants, FFT window functions, and error types for frequency analysis.

use std::fmt;
use std::io;

/// The smallest and largest FFT size.
pub const MIN_FFT: usize = 256;
pub const MAX_FFT: usize = 65_536;
/// The level shown for silence (and the floor of every bin).
pub const FLOOR_DB: f32 = -200.0;

/// The window applied before the FFT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FftWindow {
    Hann,
    Blackman,
    Rectangular,
}

impl FftWindow {
    pub const ALL: [FftWindow; 3] = [FftWindow::Hann, FftWindow::Blackman, FftWindow::Rectangular];

    /// Return the display name of this FFT window function.
    pub fn name(self) -> &'static str {
        match self {
            FftWindow::Hann => "Hann",
            FftWindow::Blackman => "Blackman",
            FftWindow::Rectangular => "Rectangular",
        }
    }

    /// The window by its (case-insensitive) name.
    pub fn parse(s: &str) -> Option<FftWindow> {
        FftWindow::ALL.into_iter().find(|w| w.name().eq_ignore_ascii_case(s.trim()))
    }

    /// Compute `n` periodic window coefficients for the selected `FftWindow` shape.
    pub(super) fn coefficients(self, n: usize) -> Vec<f32> {
        let step = std::f64::consts::TAU / n as f64;
        (0..n)
            .map(|i| {
                let x = i as f64 * step;
                (match self {
                    FftWindow::Hann => 0.5 - 0.5 * x.cos(),
                    FftWindow::Blackman => 0.42 - 0.5 * x.cos() + 0.08 * (2.0 * x).cos(),
                    FftWindow::Rectangular => 1.0,
                }) as f32
            })
            .collect()
    }
}

#[derive(Debug)]
pub enum FreqError {
    /// The FFT size is not a power of two from [`MIN_FFT`] to [`MAX_FFT`].
    BadFftSize(usize),
    /// No channel is selected, or the range is empty or past the end of the document.
    BadRequest(&'static str),
    Io(io::Error),
}

impl fmt::Display for FreqError {
    /// Format a user-facing description of the frequency analysis error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FreqError::BadFftSize(n) => write!(f, "FFT size {n} is not a power of two from {MIN_FFT} to {MAX_FFT}"),
            FreqError::BadRequest(why) => f.write_str(why),
            FreqError::Io(e) => write!(f, "could not read the audio: {e}"),
        }
    }
}

impl std::error::Error for FreqError {}

impl From<io::Error> for FreqError {
    /// Wrap an audio read I/O error as `FreqError::Io`.
    fn from(e: io::Error) -> Self {
        FreqError::Io(e)
    }
}

/// Validate that `n` is a power of two within `MIN_FFT..=MAX_FFT`.
pub(super) fn check_size(n: usize) -> Result<(), FreqError> {
    if (MIN_FFT..=MAX_FFT).contains(&n) && n.is_power_of_two() { Ok(()) } else { Err(FreqError::BadFftSize(n)) }
}
