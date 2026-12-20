//! Coordinate transforms between EQ frequency/gain units and plot pixel coordinates.

use egui::Rect;

use crate::parametric_eq_ui::{MAX_HZ, MIN_HZ};

/// Maps a frequency in Hz (clamped to 20–20,000 Hz) to an x pixel coordinate on the logarithmic plot axis.
pub(super) fn hz_to_x(hz: f64, plot: Rect) -> f32 {
    let f = hz.clamp(MIN_HZ, MAX_HZ);
    let t = (f / MIN_HZ).ln() / (MAX_HZ / MIN_HZ).ln();
    plot.left() + t as f32 * plot.width()
}

/// Inverse of `hz_to_x`: maps a plot x pixel coordinate back to a frequency in Hz on the 20–20,000 Hz log scale.
pub(super) fn x_to_hz(x: f32, plot: Rect) -> f64 {
    let t = f64::from(((x - plot.left()) / plot.width().max(1.0)).clamp(0.0, 1.0));
    (MIN_HZ * (MAX_HZ / MIN_HZ).powf(t)).clamp(MIN_HZ, MAX_HZ)
}

/// Maps a gain value in dB (clamped to `-max_db..=max_db`) to a y pixel coordinate, with positive dB toward the top.
pub(super) fn db_to_y(db: f64, max_db: f64, plot: Rect) -> f32 {
    let t = ((max_db - db.clamp(-max_db, max_db)) / (2.0 * max_db)).clamp(0.0, 1.0);
    plot.top() + t as f32 * plot.height()
}

/// Inverse of `db_to_y`: maps a plot y pixel coordinate back to gain in dB, clamped to the -48..+48 dB range.
pub(super) fn y_to_db(y: f32, max_db: f64, plot: Rect) -> f64 {
    let t = f64::from(((y - plot.top()) / plot.height().max(1.0)).clamp(0.0, 1.0));
    (max_db - t * 2.0 * max_db).clamp(-48.0, 48.0)
}
