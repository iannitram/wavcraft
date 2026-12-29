use super::super::factory_presets::factory_presets;
use super::super::{open_stream, parse_params};
use super::*;

/// The filter's gain in dB at `hz`, from its taps.
fn response(p: &[f64], hz: f64) -> f64 {
    let h = taps(p, 48_000.0);
    let mid = (h.len() / 2) as f64;
    let sum: f64 = h.iter().enumerate().map(|(i, v)| v * (std::f64::consts::TAU * hz / 48_000.0 * (i as f64 - mid)).cos()).sum();
    20.0 * sum.abs().max(1e-9).log10()
}

#[test]
fn the_gain_axis_goes_there_and_back() {
    for db in [-150.0, -60.0, -3.0, 0.0, 6.0, 14.0] {
        assert!((from_axis(axis(db)) - db).abs() < 1e-9, "{db}");
    }
    assert_eq!((axis(MIN_DB), axis(0.0), from_axis(0.0)), (0.0, 1.0, MIN_DB));
}

#[test]
fn a_straight_line_runs_in_hz_on_the_gain_axis() {
    // Audition's Only The Tweeter: off at 1 kHz, 0 dB at 2 kHz; measured -5.7 dB at 1856 Hz.
    let p = parse_params(&FftFilter, "points=4 p1_hz=20 p1_db=-180 p2_hz=1000 p2_db=-180 p3_hz=2000 p3_db=0 p4_hz=24000 p4_db=0").unwrap();
    let c = GainCurve::from_params(&p);
    assert!((c.height(1500.0) - 0.5).abs() < 1e-9);
    assert!((20.0 * c.gain(1798.8281).log10() + 8.29).abs() < 0.05);
    assert_eq!((c.gain(900.0), c.gain(5000.0)), (0.0, 1.0));
}

#[test]
fn presets_have_the_measured_response() {
    // (preset, Hz, dB) from Audition's output on an impulse.
    let list = factory_presets("fft_filter");
    for (name, hz, want) in [
        ("Cassette Tape Frequency Response", 10_000.0, -2.26),
        ("Cassette Tape Frequency Response", 16_000.0, -6.37),
        ("De-Esser", 7000.0, -4.71),
        ("De-Esser", 8500.0, -8.57),
        ("C Major Triad", 60.0586, -21.1),
        ("C Major Triad", 1000.4883, -44.08),
    ] {
        let p = &list.iter().find(|(n, _)| *n == name).unwrap().1;
        let got = response(p, hz);
        assert!((got - want).abs() < 0.15, "{name} at {hz} Hz: {got} dB, wanted {want}");
    }
}

#[test]
fn every_window_and_size_keeps_a_flat_curve_flat() {
    for window in 0..WINDOWS.len() {
        for size in [0, 6, 10] {
            let p = parse_params(&FftFilter, &format!("window={window} fft_size={size}")).unwrap();
            let h = taps(&p, 48_000.0);
            assert_eq!(h.len(), 32 << size);
            assert!((h[h.len() / 2] - 1.0).abs() < 1e-9);
            assert!(h.iter().enumerate().all(|(i, v)| i == h.len() / 2 || v.abs() < 1e-9));
        }
    }
}

#[test]
fn process_block_handles_empty_and_mismatched_stereo_slices() {
    let p = parse_params(&FftFilter, "fft_size=0").unwrap();
    let mut s = open_stream(&FftFilter, &p, 2, 48_000).unwrap();
    s.process_block(&[], &mut []);
    let (mut e0, mut e1) = (Vec::new(), Vec::new());
    s.process_block(&[&[], &[]], &mut [&mut e0, &mut e1]);
    let (in0, in1) = (vec![0.25f32; 64], vec![-0.25f32; 17]);
    let (mut out0, mut out1) = (vec![0.0f32; 64], vec![0.0f32; 17]);
    s.process_block(&[&in0, &in1], &mut [&mut out0, &mut out1]);
    assert!(out0.iter().chain(&out1).all(|v| v.is_finite()));
    let (mut m0, mut m1) = (vec![0.0f32; 32], vec![0.0f32; 32]);
    s.process_block(&[&in0[..32]], &mut [&mut m0, &mut m1]);
    assert!(m0.iter().chain(&m1).all(|v| v.is_finite()));
}
