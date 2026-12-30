//! Tests for `gain_envelope` linear, spline, and monotone interpolation.

use super::super::*;

/// Assert that `got` succeeds and matches `want` within `1e-5`.
fn assert_close(got: Result<Vec<f32>, GainError>, want: &[f32]) {
    let got = match got {
        Ok(values) => values,
        Err(e) => panic!("unexpected error: {e:?}"),
    };
    assert_eq!(got.len(), want.len());
    for (a, b) in got.iter().zip(want.iter()) {
        assert!((a - b).abs() < 1e-5, "got {a}, want {b}");
    }
}

#[test]
fn linear_interpolates_and_clamps() {
    let points = [(0.0, 0.0), (1.0, 1.0)];
    let times = [-1.0, 0.0, 0.25, 1.0, 2.0];
    assert_close(gain_envelope(&points, &times, Interp::Linear), &[0.0, 0.0, 0.25, 1.0, 1.0]);
}

#[test]
fn linear_multi_segment_values() {
    let points = [(0.0, 0.0), (0.5, 1.0), (1.0, 0.2)];
    assert_close(gain_envelope(&points, &[0.25, 0.75], Interp::Linear), &[0.5, 0.6]);
}

#[test]
fn spline_passes_through_every_knot() {
    let points = [(0.0, 0.0), (1.0, 1.0), (2.0, 0.0)];
    assert_close(gain_envelope(&points, &[0.0, 1.0, 2.0], Interp::Spline), &[0.0, 1.0, 0.0]);
}

#[test]
fn spline_midpoints_match_hermite() {
    let points = [(0.0, 0.0), (1.0, 1.0), (2.0, 0.0)];
    assert_close(gain_envelope(&points, &[0.5, 1.25], Interp::Spline), &[0.625, 0.890625]);
}

#[test]
fn spline_reproduces_straight_line_data() {
    let points = [(0.0, 0.0), (1.0, 0.5), (2.0, 1.0)];
    assert_close(gain_envelope(&points, &[0.3, 1.7], Interp::Spline), &[0.15, 0.85]);
}

#[test]
fn non_finite_points_are_an_error() {
    assert_eq!(gain_envelope(&[(0.0, 0.0), (f32::NAN, 1.0)], &[0.5], Interp::Linear), Err(GainError::NonFinite));
    assert_eq!(gain_envelope(&[(0.0, 0.0), (1.0, f32::INFINITY)], &[0.5], Interp::Spline), Err(GainError::NonFinite));
}

#[test]
fn times_must_strictly_increase() {
    assert_eq!(gain_envelope(&[(0.0, 0.0), (0.0, 1.0)], &[0.5], Interp::Linear), Err(GainError::NotIncreasing));
    assert_eq!(gain_envelope(&[(0.0, 0.0), (1.0, 1.0), (0.5, 0.0)], &[0.5], Interp::Spline), Err(GainError::NotIncreasing));
}

#[test]
fn fewer_than_two_points_is_an_error() {
    assert_eq!(gain_envelope(&[(0.0, 0.0)], &[0.5], Interp::Linear), Err(GainError::TooFewPoints));
}

#[test]
fn monotone_passes_through_every_knot() {
    let points = [(0.0, 0.0), (1.0, 1.0), (2.0, 0.0)];
    assert_close(gain_envelope(&points, &[0.0, 1.0, 2.0], Interp::Monotone), &[0.0, 1.0, 0.0]);
}

#[test]
fn monotone_flat_segments_stay_flat() {
    let points = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)];
    assert_close(gain_envelope(&points, &[0.5, 1.5], Interp::Monotone), &[0.0, 0.0]);
}

#[test]
fn monotone_step_has_no_overshoot() {
    let points = [(0.0, 0.0), (1.0, 0.0), (2.0, 1.0), (3.0, 1.0)];
    assert_close(gain_envelope(&points, &[0.5, 1.5, 2.5], Interp::Monotone), &[0.0, 0.5, 1.0]);
}

#[test]
fn monotone_unequal_spacing_uses_weighted_tangent() {
    let points = [(0.0, 0.0), (1.0, 1.0), (3.0, 1.5), (4.0, 1.5)];
    assert_close(gain_envelope(&points, &[0.5, 2.0, 3.5], Interp::Monotone), &[0.5714286, 1.3571428, 1.5]);
}

#[test]
fn monotone_zeroes_tangent_at_extremum() {
    let points = [(0.0, 0.0), (1.0, 1.0), (2.0, 0.0)];
    assert_close(gain_envelope(&points, &[0.25, 1.75], Interp::Monotone), &[0.296875, 0.296875]);
}

#[test]
fn monotone_never_overshoots_neighbouring_knots() {
    let sequences: [&[(f32, f32)]; 4] = [
        &[(0.0, 0.0), (1.0, 0.0), (2.0, 1.0), (3.0, 1.0)],
        &[(0.0, 1.0), (1.0, 0.0), (2.0, 1.0), (3.0, 0.5), (4.0, 0.5)],
        &[(0.0, 0.0), (1.0, 1.0), (2.0, 0.0)],
        &[(0.0, 0.2), (1.0, 0.2), (2.0, 0.9), (3.0, 0.2)],
    ];
    for points in sequences {
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let lo = a.1.min(b.1);
            let hi = a.1.max(b.1);
            let times: Vec<f32> = (0..=100).map(|j| (f64::from(a.0) + (f64::from(b.0) - f64::from(a.0)) * f64::from(j) / 100.0) as f32).collect();
            let Ok(values) = gain_envelope(points, &times, Interp::Monotone) else {
                panic!("valid points rejected");
            };
            for v in values {
                assert!(v >= lo - 1e-6 && v <= hi + 1e-6, "value {v} outside [{lo}, {hi}]");
            }
        }
    }
}

#[test]
fn monotone_rejects_bad_points_like_linear() {
    assert_eq!(gain_envelope(&[(0.0, 0.0), (f32::NAN, 1.0)], &[0.5], Interp::Monotone), Err(GainError::NonFinite));
    assert_eq!(gain_envelope(&[(0.0, 0.0), (1.0, f32::INFINITY)], &[0.5], Interp::Monotone), Err(GainError::NonFinite));
    assert_eq!(gain_envelope(&[(0.0, 0.0), (0.0, 1.0)], &[0.5], Interp::Monotone), Err(GainError::NotIncreasing));
    assert_eq!(gain_envelope(&[(0.0, 0.0)], &[0.5], Interp::Monotone), Err(GainError::TooFewPoints));
}

#[test]
fn monotone_validation_too_few_precedes_nonfinite() {
    assert_eq!(gain_envelope(&[(f32::NAN, 0.0)], &[0.5], Interp::Monotone), Err(GainError::TooFewPoints));
}

#[test]
fn monotone_validation_nonfinite_precedes_not_increasing() {
    assert_eq!(gain_envelope(&[(0.0, 0.0), (0.0, f32::NAN)], &[0.5], Interp::Monotone), Err(GainError::NonFinite));
}
