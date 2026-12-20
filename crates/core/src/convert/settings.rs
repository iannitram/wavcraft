//! Conversion quality, settings parsing/formatting, and validation helpers.

use soundcraft_audio_io::SampleFormat;

use crate::doc::edit::EditError;
use crate::io::MAX_SAMPLE_RATE_HZ;
use crate::save::SampleType;

mod config;
pub use config::ConvertSettings;

/// How good the resampling is, and how slow. All four are free of audible aliasing in normal use;
/// the higher ones keep more of the top octave and reject more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quality {
    Draft,
    Normal,
    #[default]
    High,
    Best,
}

impl Quality {
    pub const ALL: [Quality; 4] = [Quality::Draft, Quality::Normal, Quality::High, Quality::Best];

    /// Lowercase name for this quality preset.
    pub fn name(self) -> &'static str {
        match self {
            Quality::Draft => "draft",
            Quality::Normal => "normal",
            Quality::High => "high",
            Quality::Best => "best",
        }
    }

    /// Parses a quality preset name case-insensitively.
    pub fn parse(s: &str) -> Option<Quality> {
        Quality::ALL.into_iter().find(|q| q.name().eq_ignore_ascii_case(s.trim()))
    }

    /// Sinc lobes (zero crossings) on each side of the centre, in units of the lower rate.
    pub(super) fn lobes(self) -> f64 {
        match self {
            Quality::Draft => 8.0,
            Quality::Normal => 16.0,
            Quality::High => 32.0,
            Quality::Best => 64.0,
        }
    }

    /// Kaiser window shape: higher rejects more and widens the transition.
    pub(super) fn beta(self) -> f64 {
        match self {
            Quality::Draft => 6.0,
            Quality::Normal => 8.0,
            Quality::High => 9.5,
            Quality::Best => 11.0,
        }
    }

    /// Where the low-pass sits, as a share of the lower Nyquist frequency.
    pub(super) fn rolloff(self) -> f64 {
        match self {
            Quality::Draft => 0.90,
            Quality::Normal => 0.94,
            Quality::High => 0.96,
            Quality::Best => 0.98,
        }
    }

    /// Fractional offsets tabulated per input frame.
    pub(super) fn phases(self) -> usize {
        match self {
            Quality::Draft => 128,
            Quality::Normal => 256,
            Quality::High => 512,
            Quality::Best => 1024,
        }
    }
}

/// The sample format a save of `t` reads back from a [`crate::doc::SourceFormat`] (32-bit integer
/// saves as float, so it is stored as float).
pub(super) fn format_for(t: SampleType) -> SampleFormat {
    match t {
        SampleType::Int16 => SampleFormat::Int16,
        SampleType::Int24 => SampleFormat::Int24,
        SampleType::Int32 | SampleType::Float32 => SampleFormat::Float32,
        SampleType::Float64 => SampleFormat::Float64,
    }
}

/// Builds an [`EditError::Unsupported`] with the given reason.
pub(super) fn unsupported(why: impl Into<String>) -> EditError {
    EditError::Unsupported(why.into())
}

/// Rejects sample rates outside `1..=MAX_SAMPLE_RATE_HZ`.
pub(super) fn check_rate(rate: u32) -> Result<(), EditError> {
    if rate == 0 || rate > MAX_SAMPLE_RATE_HZ {
        return Err(unsupported(format!("{rate} Hz is not a usable sample rate (1 to {MAX_SAMPLE_RATE_HZ})")));
    }
    Ok(())
}
