//! Constants, parameter types, and error definitions for stretch-to-duration fitting.

/// The ratio range `stretch_pitch` accepts (0.1 to 10).
pub const SUPPORTED: FitLimits = FitLimits { min: 0.1, max: 10.0 };

/// How many frames the stretched buffer may differ from the target (the stretch rounds
/// `current x ratio` to the nearest frame, so in practice the difference is 0).
pub const TOLERANCE_FRAMES: u64 = 1;

/// The ratio range a caller allows. It is narrowed to [`SUPPORTED`] when it is wider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FitLimits {
    pub min: f64,
    pub max: f64,
}

/// The wanted length of the result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// A length in frames.
    Frames(u64),
    /// A length in seconds (turned into frames at the sample rate, rounded to the nearest).
    Seconds(f64),
}

/// Why a stretch-to-fit was refused.
#[derive(Debug, Clone, PartialEq)]
pub enum FitError {
    /// The selection is empty, so there is nothing to scale.
    ZeroCurrent,
    /// The target is zero, negative, not a number, infinite, or rounds to no frames.
    BadTarget(String),
    /// The limits are not numbers, not above zero, or min is above max.
    InvalidLimits,
    /// The ratio is outside the allowed range (the message names the range, "0.1 to 10" say).
    OutOfRange { ratio: f64, min: f64, max: f64 },
    /// The sample buffer is empty or its channels differ in length.
    BadInput(String),
    /// The stretch itself failed.
    Stretch(String),
    /// Cancelled.
    Cancelled,
}

impl std::fmt::Display for FitError {
    /// Formats a human-readable message explaining why the stretch-to-fit request failed.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FitError::ZeroCurrent => write!(f, "the selection is empty"),
            FitError::BadTarget(why) => write!(f, "bad target length: {why}"),
            FitError::InvalidLimits => write!(f, "the stretch limits are not valid"),
            FitError::OutOfRange { ratio, min, max } => write!(f, "ratio {ratio} is outside the allowed {min} to {max}"),
            FitError::BadInput(why) => write!(f, "bad audio: {why}"),
            FitError::Stretch(why) => write!(f, "stretch failed: {why}"),
            FitError::Cancelled => write!(f, "cancelled"),
        }
    }
}

impl std::error::Error for FitError {}
