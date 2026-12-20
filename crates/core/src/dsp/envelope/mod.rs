//! Piecewise-linear fade envelope implementation.
//!
//! Sanitizes inputs according to these rules:
//! 1. Drop every point whose time is not finite (NaN or infinity).
//! 2. Replace every non-finite gain (NaN or infinity) with 1.0. Keep the point.
//! 3. Keep the order of the remaining points. Drop a point whose time is not strictly greater than
//!    the time of the last kept point.
//! 4. If no points remain, return an empty Vec.
//! 5. Otherwise run the existing algorithm unchanged, on the kept points only.

mod cubic;
mod linear;

#[cfg(test)]
mod tests;

pub use linear::piecewise_linear;

/// Interpolation mode for [`gain_envelope`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interp {
    Linear,
    Spline,
    /// Monotone cubic Hermite (Fritsch-Butland PCHIP tangents): passes through
    /// every point and never overshoots the values of neighbouring knots.
    Monotone,
}

/// Reasons [`gain_envelope`] rejects its keyframes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GainError {
    TooFewPoints,
    NonFinite,
    NotIncreasing,
}

/// Evaluates a time-varying gain curve through `points` (time, gain) at `times`.
///
/// Checks run in order: at least two points, all times and gains finite, and
/// strictly increasing times; the first failure is returned as a [`GainError`].
/// Times before the first point or after the last point clamp to that point's
/// gain in both modes. `Interp::Linear` reuses [`piecewise_linear`];
/// `Interp::Spline` is a cubic Hermite curve with Catmull-Rom tangents, so it
/// passes through every point and equals the linear result for two points.
pub fn gain_envelope(points: &[(f32, f32)], times: &[f32], interp: Interp) -> Result<Vec<f32>, GainError> {
    if points.len() < 2 {
        return Err(GainError::TooFewPoints);
    }
    if points.iter().any(|&(t, g)| !t.is_finite() || !g.is_finite()) {
        return Err(GainError::NonFinite);
    }
    if points.windows(2).any(|w| w[1].0.partial_cmp(&w[0].0) != Some(std::cmp::Ordering::Greater)) {
        return Err(GainError::NotIncreasing);
    }

    match interp {
        Interp::Linear => Ok(piecewise_linear(points, times)),
        Interp::Spline => Ok(cubic::spline_eval(points, times)),
        Interp::Monotone => Ok(cubic::monotone_eval(points, times)),
    }
}
