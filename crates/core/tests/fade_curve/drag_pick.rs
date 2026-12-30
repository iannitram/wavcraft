//! Tests for `curve_from_drag` selection, clamping, ties, and NaN handling.

use super::*;

#[test]
fn a_drag_to_each_curves_own_value_picks_that_curve() {
    for kind in KINDS {
        let own = fade_gain(kind, 0.25);
        assert_eq!(curve_from_drag(0.25, own), kind, "{kind:?}");
    }
    // The same values typed by hand.
    assert_eq!(curve_from_drag(0.25, 0.086_475_49), CurveKind::Exponential);
    assert_eq!(curve_from_drag(0.25, 0.146_446_61), CurveKind::Cosine);
    assert_eq!(curve_from_drag(0.25, 0.25), CurveKind::Linear);
    assert_eq!(curve_from_drag(0.25, 0.511_883_4), CurveKind::Logarithmic);
}

#[test]
fn a_drag_in_between_picks_the_nearest_curve() {
    // The four values at t = 0.25 are 0.0865, 0.1464, 0.25 and 0.5119; the halfway points are
    // 0.1165, 0.1982 and 0.3819.
    assert_eq!(curve_from_drag(0.25, 0.11), CurveKind::Exponential);
    assert_eq!(curve_from_drag(0.25, 0.12), CurveKind::Cosine);
    assert_eq!(curve_from_drag(0.25, 0.19), CurveKind::Cosine);
    assert_eq!(curve_from_drag(0.25, 0.20), CurveKind::Linear);
    assert_eq!(curve_from_drag(0.25, 0.38), CurveKind::Linear);
    assert_eq!(curve_from_drag(0.25, 0.39), CurveKind::Logarithmic);
}

#[test]
fn a_drag_at_the_middle_tells_three_curves_apart_and_gives_linear_for_the_tie() {
    assert_eq!(curve_from_drag(0.5, 0.74), CurveKind::Logarithmic);
    assert_eq!(curve_from_drag(0.5, 0.24), CurveKind::Exponential);
    assert_eq!(curve_from_drag(0.5, 0.6), CurveKind::Linear);
    // Linear and Cosine are both 0.5 here: the earlier one in ALL wins.
    assert_eq!(curve_from_drag(0.5, 0.5), CurveKind::Linear);
}

#[test]
fn a_drag_gain_outside_0_to_1_is_clamped() {
    assert_eq!(curve_from_drag(0.25, -5.0), CurveKind::Exponential);
    assert_eq!(curve_from_drag(0.25, f32::NEG_INFINITY), CurveKind::Exponential);
    assert_eq!(curve_from_drag(0.25, 5.0), CurveKind::Logarithmic);
    assert_eq!(curve_from_drag(0.25, f32::INFINITY), CurveKind::Logarithmic);
}

#[test]
fn a_drag_with_t_outside_0_to_1_is_clamped() {
    // t = 3 acts as t = 1, where every shape is 1: Linear. t = -3 acts as 0: Linear.
    assert_eq!(curve_from_drag(3.0, 0.5), CurveKind::Linear);
    assert_eq!(curve_from_drag(-3.0, 0.5), CurveKind::Linear);
    // t = 1.5 acts as 1.
    assert_eq!(curve_from_drag(1.5, 0.99), CurveKind::Linear);
}

#[test]
fn nan_and_the_ends_give_linear() {
    assert_eq!(curve_from_drag(f32::NAN, 0.9), CurveKind::Linear);
    assert_eq!(curve_from_drag(0.25, f32::NAN), CurveKind::Linear);
    assert_eq!(curve_from_drag(0.0, 0.3), CurveKind::Linear);
    assert_eq!(curve_from_drag(1.0, 0.3), CurveKind::Linear);
}

#[test]
fn a_drag_gain_is_clamped_to_exactly_0_and_1_not_nearer_values() {
    // At t = 0.1 the values are Exponential 0.0288, Cosine 0.0245, Linear 0.1, Logarithmic 0.2788, so a
    // gain of 0 (or below) is nearest to Cosine; a clamp that stopped at 0.1 would pick Linear.
    assert_eq!(curve_from_drag(0.1, 0.0), CurveKind::Cosine);
    assert_eq!(curve_from_drag(0.1, -3.0), CurveKind::Cosine);
    // At t = 0.9 the values are 0.771, 0.9756, 0.9 and 0.959, so a gain of 1 (or above) is nearest to
    // Cosine; a clamp that stopped at 0.9 would pick Linear.
    assert_eq!(curve_from_drag(0.9, 1.0), CurveKind::Cosine);
    assert_eq!(curve_from_drag(0.9, 7.0), CurveKind::Cosine);
}
