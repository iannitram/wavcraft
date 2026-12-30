//! A217 (core): the RMS level reading beside the peak meter.

use wavcraft_core::levels::FLOOR_DB;
use wavcraft_core::levels::rms::{MAX_WINDOW, RMS_WINDOW_MS, RmsLevels, RmsMeter, mean_square_to_db, window_samples};

#[path = "rms_reading/levels.rs"]
mod levels;
#[path = "rms_reading/meter.rs"]
mod meter;

/// Generates `n` samples of a sine wave with the given amplitude and period.
fn sine(amp: f32, period: usize, n: usize) -> Vec<f32> {
    (0..n).map(|i| amp * (std::f32::consts::TAU * i as f32 / period as f32).sin()).collect()
}

/// Returns whether two dB readings agree within 0.01 dB.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}
