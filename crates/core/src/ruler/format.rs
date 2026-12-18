//! Tick label formatting for decimal seconds and minutes:seconds formats.

use super::types::{MAX_SECONDS, RulerError, RulerFormat};

/// The label for a tick at `ms` milliseconds when the step is `step_ms`.
pub(super) fn label_for(ms: u64, step_ms: u64, format: RulerFormat) -> String {
    // 1. how many fraction digits are shown
    let decimals: u32 = match format {
        RulerFormat::Decimal => {
            if step_ms >= 1000 {
                0
            } else if step_ms >= 100 {
                1
            } else if step_ms >= 10 {
                2
            } else {
                3
            }
        }
        RulerFormat::MinSec => {
            if step_ms >= 1000 {
                0
            } else {
                3
            }
        }
    };
    // 2. the size in milliseconds of the last digit shown: 1000, 100, 10 or 1
    let unit: u64 = match decimals {
        0 => 1000,
        1 => 100,
        2 => 10,
        _ => 1,
    };
    // 3. round ms half-up to a multiple of unit
    let rounded = (ms + unit / 2) / unit * unit;
    // 4. whole seconds and the fraction digits (an integer; zero-padded to `decimals` digits when printed)
    let whole = rounded / 1000;
    let frac = rounded % 1000 / unit;
    // 5. write it
    match format {
        RulerFormat::Decimal => {
            if decimals == 0 {
                format!("{whole}s")
            } else {
                format!("{whole}.{frac:0width$}s", width = decimals as usize)
            }
        }
        RulerFormat::MinSec => {
            let h = whole / 3600;
            let m = whole / 60 % 60;
            let s = whole % 60;
            let base = if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") };
            if decimals == 3 { format!("{base}.{frac:03}") } else { base }
        }
    }
}

/// The label for a tick at `seconds` when the step is `step` seconds.
pub fn format_label(seconds: f64, step: f64, format: RulerFormat) -> Result<String, RulerError> {
    if !seconds.is_finite() || !step.is_finite() {
        return Err(RulerError::NotFinite);
    }
    if seconds < 0.0 {
        return Err(RulerError::NegativeTime);
    }
    if seconds > MAX_SECONDS {
        return Err(RulerError::TimeTooLarge);
    }
    if step <= 0.0 {
        return Err(RulerError::NonPositiveStep);
    }

    let ms = (seconds * 1000.0).round() as u64;
    let step_ms = (step * 1000.0).round() as u64;

    Ok(label_for(ms, step_ms, format))
}
