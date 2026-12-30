//! A077-a: fade curve shapes (linear, logarithmic, cosine, exponential), the in-place fades and the
//! drag-to-curve pick. Core maths only.

use wavcraft_core::dsp::fade_curve::{CurveKind, curve_from_drag, fade_gain, fade_in, fade_out};

#[path = "fade_curve/drag_pick.rs"]
mod drag_pick;
#[path = "fade_curve/in_place.rs"]
mod in_place;

/// Assert two floats match within `1e-6`.
fn close(a: f32, b: f32) {
    assert!((a - b).abs() <= 1e-6, "{a} != {b}");
}

/// Assert two float slices match elementwise within `1e-6`.
fn close_all(got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len(), "{got:?} vs {want:?}");
    for (a, b) in got.iter().zip(want) {
        close(*a, *b);
    }
}

const KINDS: [CurveKind; 4] = [CurveKind::Linear, CurveKind::Logarithmic, CurveKind::Cosine, CurveKind::Exponential];

#[test]
fn all_lists_the_four_shapes_in_tie_order() {
    assert_eq!(CurveKind::ALL, KINDS);
}

#[test]
fn every_curve_is_exactly_zero_at_the_start_and_one_at_the_end() {
    for kind in KINDS {
        assert_eq!(fade_gain(kind, 0.0), 0.0, "{kind:?} start");
        assert_eq!(fade_gain(kind, 1.0), 1.0, "{kind:?} end");
    }
}

#[test]
fn every_curve_never_decreases_and_stays_in_range() {
    for kind in KINDS {
        let mut last = 0.0_f32;
        for step in 0..=1000 {
            let g = fade_gain(kind, step as f32 / 1000.0);
            assert!(g >= last, "{kind:?} fell at step {step}: {g} < {last}");
            assert!((0.0..=1.0).contains(&g), "{kind:?} left 0..1 at step {step}: {g}");
            last = g;
        }
    }
}

#[test]
fn linear_is_the_identity() {
    for t in [0.0_f32, 0.125, 0.25, 0.5, 0.75, 0.875, 1.0] {
        assert_eq!(fade_gain(CurveKind::Linear, t), t);
    }
}

#[test]
fn the_middle_values_order_log_above_linear_above_exponential() {
    let log = fade_gain(CurveKind::Logarithmic, 0.5);
    let cos = fade_gain(CurveKind::Cosine, 0.5);
    let exp = fade_gain(CurveKind::Exponential, 0.5);
    assert_eq!(cos, 0.5);
    assert!(log > 0.5, "{log}");
    assert!(exp < 0.5, "{exp}");
    close(log, 0.740_362_7);
    close(exp, 0.240_253_07);
}

#[test]
fn curve_values_at_a_quarter_and_three_quarters() {
    close(fade_gain(CurveKind::Logarithmic, 0.25), 0.511_883_4);
    close(fade_gain(CurveKind::Cosine, 0.25), 0.146_446_61);
    close(fade_gain(CurveKind::Exponential, 0.25), 0.086_475_49);
    close(fade_gain(CurveKind::Logarithmic, 0.75), 0.889_301_7);
    close(fade_gain(CurveKind::Cosine, 0.75), 0.853_553_4);
    close(fade_gain(CurveKind::Exponential, 0.75), 0.513_712_6);
}

#[test]
fn t_is_clamped_and_nan_is_zero() {
    for kind in KINDS {
        assert_eq!(fade_gain(kind, -0.5), 0.0, "{kind:?} below");
        assert_eq!(fade_gain(kind, f32::NEG_INFINITY), 0.0, "{kind:?} -inf");
        assert_eq!(fade_gain(kind, 1.5), 1.0, "{kind:?} above");
        assert_eq!(fade_gain(kind, f32::INFINITY), 1.0, "{kind:?} +inf");
        assert_eq!(fade_gain(kind, f32::NAN), 0.0, "{kind:?} nan");
    }
}
