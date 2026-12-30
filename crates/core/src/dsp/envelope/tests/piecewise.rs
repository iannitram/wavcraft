//! Tests for `piecewise_linear` interpolation and point sanitization.

use super::super::*;

#[test]
fn piecewise_linear_ramp_is_exact() {
    let points = [(0.0, 0.0), (1.0, 1.0)];
    let times = [0.0, 0.25, 0.5, 0.75, 1.0];
    let expected = [0.0, 0.25, 0.5, 0.75, 1.0];
    let result = piecewise_linear(&points, &times);
    assert_eq!(result, expected);
}

#[test]
fn piecewise_linear_multi_segment_shape() {
    let points = [(0.0, 0.0), (0.5, 1.0), (1.0, 0.2)];
    let times = [-0.1, 0.25, 0.5, 0.75, 1.0, 1.5];
    let expected = [0.0, 0.5, 1.0, 0.6, 0.2, 0.2];
    let result = piecewise_linear(&points, &times);
    assert_eq!(result.len(), expected.len());
    for (a, b) in result.iter().zip(expected.iter()) {
        assert!((a - b).abs() < 1e-6);
    }
}

#[test]
fn piecewise_linear_mid_ramp_scaled() {
    let points = [(0.0, 0.0), (2.0, 0.5)];
    let times = [0.5, 1.0, 3.0];
    let expected = [0.125, 0.25, 0.5];
    let result = piecewise_linear(&points, &times);
    assert_eq!(result, expected);
}

#[test]
fn piecewise_linear_empty_points_returns_empty() {
    let points: [(f32, f32); 0] = [];
    let times = [0.0, 0.5];
    let result = piecewise_linear(&points, &times);
    assert!(result.is_empty());
}

#[test]
fn non_finite_gain_becomes_unity() {
    let points = [(0.0, 0.0), (0.5, f32::NAN), (1.0, 1.0)];
    let times = [0.25, 0.5, 0.75];
    let expected = [0.5, 1.0, 1.0];
    assert_eq!(piecewise_linear(&points, &times), expected);
}

#[test]
fn infinite_gain_becomes_unity() {
    let points = [(0.0, f32::INFINITY), (1.0, 0.5)];
    let times = [0.0, 0.5, 1.0];
    let expected = [1.0, 0.75, 0.5];
    assert_eq!(piecewise_linear(&points, &times), expected);
}

#[test]
fn non_increasing_time_point_is_dropped() {
    let points = [(0.0, 0.0), (1.0, 1.0), (0.5, 0.25), (2.0, 0.0)];
    let times = [0.25, 1.25, 2.5];
    let expected = [0.25, 0.75, 0.0];
    assert_eq!(piecewise_linear(&points, &times), expected);
}

#[test]
fn equal_time_point_is_dropped() {
    let points = [(0.0, 0.0), (1.0, 1.0), (1.0, 0.5), (2.0, 0.0)];
    let times = [0.5, 1.5];
    let expected = [0.5, 0.5];
    assert_eq!(piecewise_linear(&points, &times), expected);
}

#[test]
fn non_finite_time_point_is_dropped() {
    let points = [(f32::NAN, 0.3), (0.0, 0.0), (1.0, 1.0)];
    let times = [-1.0, 0.5];
    let expected = [0.0, 0.5];
    assert_eq!(piecewise_linear(&points, &times), expected);
}

#[test]
fn all_points_dropped_gives_empty() {
    let points = [(f32::NAN, 0.3)];
    let times = [0.5];
    let expected: [f32; 0] = [];
    assert_eq!(piecewise_linear(&points, &times), expected);
}
