//! Unit tests for the Audition-style Mastering effect.

use std::f64::consts::TAU;

use super::super::factory_presets::factory_presets;
use super::super::{open_stream, parse_params};
use super::*;

#[path = "mastering_tests/presets.rs"]
mod presets;

const RATE: u32 = 48_000;

/// Parses a neutral Mastering parameter set with every processing stage bypassed.
fn flat_params() -> Vec<f64> {
    parse_params(&Mastering, "low_on=0 peak_on=0 high_on=0 reverb=0 exciter=0 widener=0 maximizer=0 output_gain_db=0").unwrap()
}

/// Generates a sine wave at `freq_hz` and amplitude `amp` for `frames` samples.
fn sine(freq_hz: f64, amp: f64, frames: usize) -> Vec<f32> {
    (0..frames).map(|n| (amp * (TAU * freq_hz * n as f64 / f64::from(RATE)).sin()) as f32).collect()
}

/// Computes the RMS level of `samples` in decibels full scale.
fn rms_db(samples: &[f32]) -> f64 {
    let mean_sq = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum::<f64>() / samples.len().max(1) as f64;
    10.0 * mean_sq.max(1e-24).log10()
}

/// Computes the peak magnitude of `samples` in decibels full scale.
fn peak_db(samples: &[f32]) -> f64 {
    let pk = samples.iter().map(|s| f64::from(s.abs())).fold(0.0f64, f64::max);
    20.0 * pk.max(1e-12).log10()
}

/// Runs a stereo Mastering stream on `left` and `right` and returns both output channels.
fn run_stereo(params: &[f64], left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut s = open_stream(&Mastering, params, 2, RATE).unwrap();
    let mut out_l = vec![0.0f32; left.len()];
    let mut out_r = vec![0.0f32; right.len()];
    s.process_block(&[left, right], &mut [&mut out_l, &mut out_r]);
    (out_l, out_r)
}

#[test]
fn flat_settings_pass_audio_bit_identically() {
    let p = flat_params();
    let l = sine(440.0, 0.4, 2048);
    let r = sine(660.0, 0.4, 2048);
    let (ol, or) = run_stereo(&p, &l, &r);
    assert_eq!(ol, l);
    assert_eq!(or, r);
}

#[test]
fn eq_peaking_and_shelves_match_audition_midpoint_gain_and_slope() {
    // Peaking: +6 dB at 1 kHz, Q = 2.
    let pk =
        parse_params(&Mastering, "low_on=0 peak_on=1 peak_freq_hz=1000 peak_gain_db=6 peak_q=2 high_on=0 reverb=0 exciter=0 widener=0 maximizer=0")
            .unwrap();
    assert!((response_db(&pk, 1000.0, f64::from(RATE)) - 6.0).abs() < 0.01);
    let tone = sine(1000.0, 0.1, 8192);
    let (out, _) = run_stereo(&pk, &tone, &tone);
    let gain = rms_db(&out[2048..]) - rms_db(&tone[2048..]);
    assert!((gain - 6.0).abs() < 0.05, "peaking gain at fc: {gain}");

    // Low Shelf: +6 dB UI gain gives +6 dB at fc (200 Hz) and +12 dB at DC (20 Hz).
    let ls12 =
        parse_params(&Mastering, "low_on=1 low_freq_hz=200 low_gain_db=6 low_q=12 peak_on=0 high_on=0 reverb=0 exciter=0 widener=0 maximizer=0")
            .unwrap();
    let ls1 = parse_params(&Mastering, "low_on=1 low_freq_hz=200 low_gain_db=6 low_q=1 peak_on=0 high_on=0 reverb=0 exciter=0 widener=0 maximizer=0")
        .unwrap();
    assert!((response_db(&ls12, 200.0, f64::from(RATE)) - 6.0).abs() < 0.05);
    assert!((response_db(&ls12, 20.0, f64::from(RATE)) - 12.0).abs() < 0.1);
    // Higher shelf Q is steeper above fc (less boost bleeding into 500 Hz).
    assert!(response_db(&ls12, 500.0, f64::from(RATE)) < response_db(&ls1, 500.0, f64::from(RATE)) - 2.5);

    // High Shelf: +6 dB at 4 kHz gives +6 dB at 4 kHz and +12 dB at 16 kHz.
    let hs12 =
        parse_params(&Mastering, "low_on=0 peak_on=0 high_on=1 high_freq_hz=4000 high_gain_db=6 high_q=12 reverb=0 exciter=0 widener=0 maximizer=0")
            .unwrap();
    assert!((response_db(&hs12, 4000.0, f64::from(RATE)) - 6.0).abs() < 0.05);
    assert!((response_db(&hs12, 16_000.0, f64::from(RATE)) - 12.0).abs() < 0.15);
}

#[test]
fn widener_leaves_mid_untouched_and_scales_high_side_around_2khz() {
    // Dual-mono (pure Mid) passes unchanged even at +100 % Widener.
    let p100 = parse_params(&Mastering, "low_on=0 peak_on=0 high_on=0 reverb=0 exciter=0 widener=100 maximizer=0").unwrap();
    let mono = sine(8000.0, 0.25, 4096);
    let (ol, or) = run_stereo(&p100, &mono, &mono);
    let diff = ol.iter().zip(&mono).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(diff < 1e-6, "Mid changed by {diff}");
    assert_eq!(ol, or);

    // Pure Side at 8 kHz: +100 % doubles (+6 dB), -100 % removes it.
    let pos = sine(8000.0, 0.2, 8192);
    let neg: Vec<f32> = pos.iter().map(|&v| -v).collect();
    let (l_wide, _) = run_stereo(&p100, &pos, &neg);
    let boost = rms_db(&l_wide[2048..]) - rms_db(&pos[2048..]);
    assert!((boost - 6.02).abs() < 0.15, "8 kHz side +100 % boost: {boost} dB");

    let m100 = parse_params(&Mastering, "low_on=0 peak_on=0 high_on=0 reverb=0 exciter=0 widener=-100 maximizer=0").unwrap();
    let (l_narrow, _) = run_stereo(&m100, &pos, &neg);
    let cut = rms_db(&l_narrow[2048..]) - rms_db(&pos[2048..]);
    assert!(cut < -35.0, "8 kHz side -100 % cut: {cut} dB");

    // Low-frequency Side (200 Hz) stays near unity even at -100 %.
    let low_pos = sine(200.0, 0.2, 8192);
    let low_neg: Vec<f32> = low_pos.iter().map(|&v| -v).collect();
    let (l_low, _) = run_stereo(&m100, &low_pos, &low_neg);
    let low_change = rms_db(&l_low[2048..]) - rms_db(&low_pos[2048..]);
    assert!(low_change.abs() < 0.1, "200 Hz side should stay near unity: {low_change} dB");
}
