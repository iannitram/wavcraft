//! Tests for `scope_points` geometry, thinning, length mismatch, and non-finite inputs.

use super::*;

// ---- scope_points ----

#[test]
fn identical_channels_draw_a_vertical_line() {
    let left = [0.5, -0.25, 1.0];
    let points = scope_points(&left, &left, 10);
    assert_eq!(points.len(), 3);
    for (point, y) in points.iter().zip([0.5 * 2.0, -0.25 * 2.0, 2.0]) {
        assert_eq!(point.0, 0.0);
        close(point.1, y * FRAC_1_SQRT_2, 1e-6);
    }
}

#[test]
fn inverted_channels_draw_a_horizontal_line() {
    let left = [0.5, -0.25, 1.0];
    let right = [-0.5, 0.25, -1.0];
    let points = scope_points(&left, &right, 10);
    assert_eq!(points.len(), 3);
    for (point, x) in points.iter().zip([-1.0, 0.5, -2.0]) {
        assert_eq!(point.1, 0.0);
        close(point.0, x * FRAC_1_SQRT_2, 1e-6);
    }
}

#[test]
fn left_only_leans_left_and_right_only_leans_right() {
    let points = scope_points(&[1.0, -1.0], &[0.0, 0.0], 10);
    assert_eq!(points.len(), 2);
    close_point(points[0], -FRAC_1_SQRT_2, FRAC_1_SQRT_2);
    close_point(points[1], FRAC_1_SQRT_2, -FRAC_1_SQRT_2);
    let points = scope_points(&[0.0, 0.0], &[1.0, -1.0], 10);
    assert_eq!(points.len(), 2);
    close_point(points[0], FRAC_1_SQRT_2, FRAC_1_SQRT_2);
    close_point(points[1], -FRAC_1_SQRT_2, -FRAC_1_SQRT_2);
}

#[test]
fn a_general_pair_uses_both_formulas() {
    // l = 3, r = 1: x = (1 - 3) / sqrt2 = -sqrt2, y = (3 + 1) / sqrt2 = 2 sqrt2.
    let points = scope_points(&[3.0], &[1.0], 4);
    assert_eq!(points.len(), 1);
    close_point(points[0], -2.0 * FRAC_1_SQRT_2, 4.0 * FRAC_1_SQRT_2);
}

#[test]
fn thinning_picks_evenly_spaced_pairs_rounded_down_and_keeps_order() {
    // n = 10, max = 4: pairs 0, 2, 5, 7 (2.5 and 7.5 round down).
    let left = ramp(10);
    let right = vec![0.0; 10];
    let points = scope_points(&left, &right, 4);
    assert_eq!(points.len(), 4);
    for (point, index) in points.iter().zip([0.0_f32, 2.0, 5.0, 7.0]) {
        close_point(*point, -index * FRAC_1_SQRT_2, index * FRAC_1_SQRT_2);
    }
}

#[test]
fn thinning_reads_the_right_channel_at_the_same_pairs() {
    // Right carries the ramp, left is silent: x = y = index / sqrt2 at pairs 0, 2, 5, 7.
    let right = ramp(10);
    let points = scope_points(&[0.0; 10], &right, 4);
    assert_eq!(points.len(), 4);
    for (point, index) in points.iter().zip([0.0_f32, 2.0, 5.0, 7.0]) {
        close_point(*point, index * FRAC_1_SQRT_2, index * FRAC_1_SQRT_2);
    }
}

#[test]
fn thinning_a_long_signal_never_exceeds_the_limit() {
    // n = 1000, max = 7: pairs 0, 142, 285, 428, 571, 714, 857.
    let left = ramp(1000);
    let right = vec![0.0; 1000];
    let points = scope_points(&left, &right, 7);
    assert_eq!(points.len(), 7);
    for (point, index) in points.iter().zip([0.0_f32, 142.0, 285.0, 428.0, 571.0, 714.0, 857.0]) {
        close(point.1, index * FRAC_1_SQRT_2, 1e-3);
        close(point.0, -index * FRAC_1_SQRT_2, 1e-3);
    }
}

#[test]
fn a_signal_at_or_under_the_limit_keeps_every_pair() {
    let left = ramp(4);
    let right = vec![0.0; 4];
    for max_points in [4, 5, 100] {
        let points = scope_points(&left, &right, max_points);
        assert_eq!(points.len(), 4, "max {max_points}");
        for (point, index) in points.iter().zip([0.0_f32, 1.0, 2.0, 3.0]) {
            close(point.1, index * FRAC_1_SQRT_2, 1e-6);
        }
    }
}

#[test]
fn a_limit_of_one_keeps_the_first_pair_and_zero_keeps_nothing() {
    let left = [5.0, 6.0, 7.0];
    let right = [0.0, 0.0, 0.0];
    let points = scope_points(&left, &right, 1);
    assert_eq!(points.len(), 1);
    close_point(points[0], -5.0 * FRAC_1_SQRT_2, 5.0 * FRAC_1_SQRT_2);
    assert!(scope_points(&left, &right, 0).is_empty());
}

#[test]
fn empty_input_gives_no_points() {
    assert!(scope_points(&[], &[], 8).is_empty());
    assert!(scope_points(&[1.0], &[], 8).is_empty());
    assert!(scope_points(&[], &[1.0], 8).is_empty());
}

#[test]
fn silence_still_draws_its_points_at_the_centre() {
    let points = scope_points(&[0.0; 3], &[0.0; 3], 10);
    assert_eq!(points, vec![(0.0, 0.0); 3]);
}

#[test]
fn mismatched_lengths_use_the_common_prefix() {
    // Right is shorter: 4 pairs.
    let points = scope_points(&ramp(10), &[0.0; 4], 10);
    assert_eq!(points.len(), 4);
    close(points[3].1, 3.0 * FRAC_1_SQRT_2, 1e-6);
    // Left is shorter: 4 pairs.
    let points = scope_points(&[0.0; 4], &ramp(10), 10);
    assert_eq!(points.len(), 4);
    close(points[3].1, 3.0 * FRAC_1_SQRT_2, 1e-6);
}

#[test]
fn thinning_counts_the_common_prefix_not_the_longer_channel() {
    // n = 4 (right is short), max = 2: pairs 0 and 2, not 0 and 50.
    let left = ramp(100);
    let points = scope_points(&left, &[0.0; 4], 2);
    assert_eq!(points.len(), 2);
    close(points[0].1, 0.0, 1e-6);
    close(points[1].1, 2.0 * FRAC_1_SQRT_2, 1e-6);
}

#[test]
fn samples_that_are_not_finite_count_as_zero() {
    let points = scope_points(&[f32::NAN, 1.0], &[1.0, f32::INFINITY], 10);
    assert_eq!(points.len(), 2);
    close_point(points[0], FRAC_1_SQRT_2, FRAC_1_SQRT_2);
    close_point(points[1], -FRAC_1_SQRT_2, FRAC_1_SQRT_2);
}
