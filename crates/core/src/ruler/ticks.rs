//! Input validation and tick generation for a visible ruler range.

use super::format::label_for;
use super::steps::{coarser_step_ms, nice_step_ms};
use super::types::{MAX_SECONDS, MAX_TICKS, Ruler, RulerError, RulerFormat, Tick};

/// Refuse a range, width or spacing the ruler cannot use.
pub fn validate_ruler_input(start: f64, end: f64, width_px: f64, min_label_px: f64) -> Result<(), RulerError> {
    if !start.is_finite() || !end.is_finite() || !width_px.is_finite() || !min_label_px.is_finite() {
        return Err(RulerError::NotFinite);
    }
    if start < 0.0 {
        return Err(RulerError::NegativeTime);
    }
    if end <= start {
        return Err(RulerError::EmptyRange);
    }
    if end > MAX_SECONDS {
        return Err(RulerError::TimeTooLarge);
    }
    if width_px <= 0.0 {
        return Err(RulerError::ZeroWidth);
    }
    if min_label_px <= 0.0 {
        return Err(RulerError::ZeroSpacing);
    }
    Ok(())
}

/// The ticks for the visible range `start..=end` (seconds) over `width_px` pixels, with labels at
/// least `min_label_px` pixels apart.
pub fn ruler_ticks(start: f64, end: f64, width_px: f64, min_label_px: f64, format: RulerFormat) -> Result<Ruler, RulerError> {
    validate_ruler_input(start, end, width_px, min_label_px)?;

    let min_seconds = (end - start) / width_px * min_label_px;
    let step_ms = nice_step_ms(min_seconds, format)?;
    let step_f = step_ms as f64;
    let step = step_f / 1000.0;

    let first = (start * 1000.0 / step_f - 1.0e-6).ceil();
    let last = (end * 1000.0 / step_f + 1.0e-6).floor();

    if last < first {
        return Ok(Ruler { step, ticks: Vec::new() });
    }

    if last - first + 1.0 > MAX_TICKS as f64 {
        return Err(RulerError::TooManyTicks);
    }

    let coarser = coarser_step_ms(step_ms, format);
    let mut ticks = Vec::new();

    for k in (first as u64)..=(last as u64) {
        let ms = k * step_ms;
        let seconds = ms as f64 / 1000.0;
        let major = match coarser {
            Some(c) => ms % c == 0,
            None => true,
        };
        let label = label_for(ms, step_ms, format);
        ticks.push(Tick { seconds, major, label });
    }

    Ok(Ruler { step, ticks })
}
