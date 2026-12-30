//! Tests for in-place `fade_in` and `fade_out` sample scaling and edge lengths.

use super::*;

#[test]
fn fade_in_scales_each_sample_by_the_curve() {
    let mut linear = [2.0_f32; 5];
    fade_in(&mut linear, CurveKind::Linear);
    assert_eq!(linear, [0.0, 0.5, 1.0, 1.5, 2.0]);

    let mut log = [1.0_f32; 5];
    fade_in(&mut log, CurveKind::Logarithmic);
    close_all(&log, &[0.0, 0.511_883_4, 0.740_362_7, 0.889_301_7, 1.0]);

    let mut cos = [1.0_f32; 5];
    fade_in(&mut cos, CurveKind::Cosine);
    close_all(&cos, &[0.0, 0.146_446_61, 0.5, 0.853_553_4, 1.0]);

    let mut exp = [1.0_f32; 5];
    fade_in(&mut exp, CurveKind::Exponential);
    close_all(&exp, &[0.0, 0.086_475_49, 0.240_253_07, 0.513_712_6, 1.0]);
}

#[test]
fn fade_in_keeps_the_sign_and_shape_of_the_audio() {
    let mut samples = [1.0_f32, -1.0, 1.0, -1.0, 1.0];
    fade_in(&mut samples, CurveKind::Linear);
    assert_eq!(samples, [0.0, -0.25, 0.5, -0.75, 1.0]);
}

#[test]
fn fade_out_scales_each_sample_by_the_mirrored_curve() {
    let mut linear = [2.0_f32; 5];
    fade_out(&mut linear, CurveKind::Linear);
    assert_eq!(linear, [2.0, 1.5, 1.0, 0.5, 0.0]);

    let mut cos = [1.0_f32; 5];
    fade_out(&mut cos, CurveKind::Cosine);
    close_all(&cos, &[1.0, 0.853_553_4, 0.5, 0.146_446_61, 0.0]);
}

#[test]
fn fade_out_is_fade_in_reversed_for_every_shape() {
    for kind in KINDS {
        for n in [2_usize, 3, 9, 100] {
            let mut up = vec![1.0_f32; n];
            let mut down = vec![1.0_f32; n];
            fade_in(&mut up, kind);
            fade_out(&mut down, kind);
            up.reverse();
            assert_eq!(up, down, "{kind:?} n={n}");
        }
    }
}

#[test]
fn the_fades_start_and_end_exactly() {
    for kind in KINDS {
        let mut up = vec![1.0_f32; 64];
        fade_in(&mut up, kind);
        assert_eq!(up.first(), Some(&0.0), "{kind:?} fade-in start");
        assert_eq!(up.last(), Some(&1.0), "{kind:?} fade-in end");
        let mut down = vec![1.0_f32; 64];
        fade_out(&mut down, kind);
        assert_eq!(down.first(), Some(&1.0), "{kind:?} fade-out start");
        assert_eq!(down.last(), Some(&0.0), "{kind:?} fade-out end");
    }
}

#[test]
fn two_samples_get_zero_and_one() {
    let mut up = [3.0_f32, 3.0];
    fade_in(&mut up, CurveKind::Logarithmic);
    assert_eq!(up, [0.0, 3.0]);
    let mut down = [3.0_f32, 3.0];
    fade_out(&mut down, CurveKind::Logarithmic);
    assert_eq!(down, [3.0, 0.0]);
}

#[test]
fn an_empty_slice_is_untouched() {
    let mut empty: [f32; 0] = [];
    fade_in(&mut empty, CurveKind::Cosine);
    fade_out(&mut empty, CurveKind::Cosine);
    assert!(empty.is_empty());
}

#[test]
fn a_single_sample_is_left_unchanged() {
    for kind in KINDS {
        let mut one = [0.7_f32];
        fade_in(&mut one, kind);
        assert_eq!(one, [0.7]);
        fade_out(&mut one, kind);
        assert_eq!(one, [0.7]);
    }
}
