//! Fixed step tables and step-selection helpers for decimal and minutes:seconds rulers.

use super::types::{RulerError, RulerFormat};

/// Decimal-seconds steps in milliseconds: 1, 2 and 5 times a power of ten, 1 ms to 5,000,000 s.
const DECIMAL_STEPS_MS: &[u64] = &[
    1,
    2,
    5,
    10,
    20,
    50,
    100,
    200,
    500,
    1000,
    2000,
    5000,
    10_000,
    20_000,
    50_000,
    100_000,
    200_000,
    500_000,
    1_000_000,
    2_000_000,
    5_000_000,
    10_000_000,
    20_000_000,
    50_000_000,
    100_000_000,
    200_000_000,
    500_000_000,
    1_000_000_000,
    2_000_000_000,
    5_000_000_000,
];
/// Minutes:seconds steps in milliseconds: sub-second steps, then 1, 2, 5, 10, 15, 30 s, 1, 2, 5, 10, 15, 30 min, 1 h.
const MINSEC_STEPS_MS: &[u64] =
    &[1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10_000, 15_000, 30_000, 60_000, 120_000, 300_000, 600_000, 900_000, 1_800_000, 3_600_000];

/// The step table for `format`.
fn steps_ms(format: RulerFormat) -> &'static [u64] {
    match format {
        RulerFormat::Decimal => DECIMAL_STEPS_MS,
        RulerFormat::MinSec => MINSEC_STEPS_MS,
    }
}

/// The smallest table step, in seconds, that is at least `min_seconds`.
pub fn nice_step(min_seconds: f64, format: RulerFormat) -> Result<f64, RulerError> {
    nice_step_ms(min_seconds, format).map(|ms| ms as f64 / 1000.0)
}

/// The smallest table step, in milliseconds, that is at least `min_seconds`.
pub(super) fn nice_step_ms(min_seconds: f64, format: RulerFormat) -> Result<u64, RulerError> {
    if !min_seconds.is_finite() {
        return Err(RulerError::NotFinite);
    }
    if min_seconds <= 0.0 {
        return Err(RulerError::NonPositiveStep);
    }
    let table = steps_ms(format);
    for &s in table {
        if (s as f64) / 1000.0 >= min_seconds {
            return Ok(s);
        }
    }
    Err(RulerError::StepOutOfRange)
}

/// The next larger table step after `step_ms`, or `None` for the largest (or an unknown) step.
pub(super) fn coarser_step_ms(step_ms: u64, format: RulerFormat) -> Option<u64> {
    let table = steps_ms(format);
    let i = table.iter().position(|s| *s == step_ms)?;
    table.get(i + 1).copied()
}
