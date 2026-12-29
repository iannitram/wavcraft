use super::super::factory_presets::factory_presets;
use super::super::{open_stream, parse_params};
use super::*;

fn run(p: &[f64], x: &[f32]) -> Vec<f32> {
    let mut out = vec![0.0f32; x.len()];
    open_stream(&Distortion, p, 1, 48_000).unwrap().process_block(&[x], &mut [&mut out]);
    out
}

fn defaults() -> Vec<f64> {
    parse_params(&Distortion, "").unwrap()
}

#[test]
fn defaults_pass_audio_through() {
    let x: Vec<f32> = (0..4800).map(|n| (n as f32 * 0.05).sin() * 0.7).collect();
    for time in [0.0, 60.0] {
        let mut p = defaults();
        p[TIME_SMOOTHING] = time;
        let y = run(&p, &x);
        // The table is read in straight lines, so a level between two steps is a touch off.
        let worst = x.iter().zip(&y).skip(480).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(worst < 2e-3, "time smoothing {time}: {worst}");
    }
}

#[test]
fn each_half_of_the_wave_follows_its_own_curve() {
    let mut p = defaults();
    // Positive: flat at -20 dB. Negative: untouched.
    p[POINTS[0] + 1] = -20.0;
    p[POINTS[0] + 3] = -20.0;
    let y = run(&p, &[0.5, 0.05, -0.5, -0.05, 0.0]);
    for (got, want) in y.iter().zip([0.1, 0.1, -0.5, -0.05, 0.0]) {
        assert!((got - want).abs() < 1e-3, "{y:?}");
    }
}

#[test]
fn full_curve_smoothing_is_a_bezier_curve_and_none_is_straight_lines() {
    let pts = [(-60.0, -60.0), (-60.0, 0.0), (0.0, 0.0)];
    assert_eq!(shape(&pts, 0.0), pts.to_vec());
    let line = shape(&pts, 1.0);
    let middle = line[line.len() / 2];
    // A quadratic Bezier's middle: a quarter of each end and half the inner point.
    assert!((middle.0 + 45.0).abs() < 1e-9 && (middle.1 + 15.0).abs() < 1e-9, "{middle:?}");
    // Less smoothing pulls the curve toward the inner point.
    let tighter = shape(&pts, 0.3);
    assert!(tighter[tighter.len() / 2].1 > middle.1);
}

#[test]
fn time_smoothing_eases_into_the_curve() {
    let mut p = defaults();
    p[POINTS[0] + 3] = -20.0;
    p[POINTS[0] + 1] = -20.0;
    let x = vec![0.5f32; 9600];
    p[TIME_SMOOTHING] = 100.0;
    let y = run(&p, &x);
    // 10 ms of envelope: it starts loud and settles on the curve's -20 dB.
    assert!(y[10] > 0.4 && (y[9599] - 0.1).abs() < 1e-3, "{} {}", y[10], y[9599]);
}

#[test]
fn every_preset_stays_within_full_scale_and_bad_input_stays_finite() {
    let mut x: Vec<f32> = (0..9600).map(|n| (n as f32 * 0.03).sin()).collect();
    x[100] = f32::NAN;
    x[200] = f32::INFINITY;
    x[300] = 4.0;
    for (name, p) in factory_presets("distortion") {
        let y = run(&p, &x);
        assert!(y.iter().all(|v| v.is_finite() && v.abs() <= 1.0), "{name}");
    }
}
