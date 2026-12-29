//! A040-a: the phase scope numbers (goniometer points, balance, mid/side levels). Core only.

use std::f32::consts::FRAC_1_SQRT_2;
use wavcraft_core::meters::phase_scope::{FLOOR_DB, balance, mid_side_rms_db, scope_points};

#[path = "phase_scope/balance_and_mid_side.rs"]
mod balance_and_mid_side;
#[path = "phase_scope/scope_points.rs"]
mod scope_points;

/// Assert two floats agree within `tolerance`.
fn close(a: f32, b: f32, tolerance: f32) {
    assert!((a - b).abs() <= tolerance, "{a} != {b}");
}

/// Assert a 2D scope point matches `(x, y)` within `1e-6`.
fn close_point(got: (f32, f32), x: f32, y: f32) {
    close(got.0, x, 1e-6);
    close(got.1, y, 1e-6);
}

/// 0.0, 1.0, 2.0 ... as samples.
fn ramp(len: usize) -> Vec<f32> {
    (0..len).map(|i| i as f32).collect()
}
