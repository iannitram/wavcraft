//! Spectral selections (rectangular bands and freehand lassos) and frequency-axis mapping.

mod axis;
mod band;
mod lasso;
#[cfg(test)]
mod tests;

pub use axis::{fraction_of_hz, hz_at_fraction};
pub use band::{Band, DEFAULT_FEATHER_HZ, DEFAULT_FEATHER_MS, SpectralSelection};
pub use lasso::LassoSelection;

/// 1 at `dist <= 0`, falling along a raised cosine to 0 at `dist >= width`; 0.5 half way.
fn raised_cosine(dist: f64, width: f64) -> f64 {
    if dist <= 0.0 {
        1.0
    } else if width <= 0.0 || dist >= width {
        0.0
    } else {
        0.5 * (1.0 + (std::f64::consts::PI * dist / width).cos())
    }
}
