//! Public constants, data types and error type for the multitrack time ruler.

use std::fmt;

/// The most ticks one ruler may hold.
pub const MAX_TICKS: usize = 2000;
/// The latest time (seconds) the ruler accepts, about 31 years.
pub const MAX_SECONDS: f64 = 1.0e9;

/// How tick labels are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulerFormat {
    /// `12s`, `0.25s`.
    Decimal,
    /// `m:ss`, `h:mm:ss`, with `.mmm` when the step is under one second.
    MinSec,
}

/// Why the ruler refused its input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulerError {
    NotFinite,
    NegativeTime,
    EmptyRange,
    ZeroWidth,
    ZeroSpacing,
    TimeTooLarge,
    NonPositiveStep,
    StepOutOfRange,
    TooManyTicks,
}

impl fmt::Display for RulerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RulerError::NotFinite => f.write_str("ruler input is not a finite number"),
            RulerError::NegativeTime => f.write_str("ruler time is negative"),
            RulerError::EmptyRange => f.write_str("ruler range is empty or reversed: the end must be after the start"),
            RulerError::ZeroWidth => f.write_str("ruler width must be more than 0 pixels"),
            RulerError::ZeroSpacing => f.write_str("ruler label spacing must be more than 0 pixels"),
            RulerError::TimeTooLarge => write!(f, "ruler time is beyond {MAX_SECONDS} seconds"),
            RulerError::NonPositiveStep => f.write_str("ruler step must be more than 0 seconds"),
            RulerError::StepOutOfRange => write!(f, "no ruler step is wide enough for that label spacing"),
            RulerError::TooManyTicks => write!(f, "that range needs more than {MAX_TICKS} ruler ticks"),
        }
    }
}

impl std::error::Error for RulerError {}

/// One tick: where it is, whether it is a major tick, and its label.
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    pub seconds: f64,
    pub major: bool,
    pub label: String,
}

/// The chosen step (seconds) and the ticks, in increasing time order.
#[derive(Clone, Debug, PartialEq)]
pub struct Ruler {
    pub step: f64,
    pub ticks: Vec<Tick>,
}
