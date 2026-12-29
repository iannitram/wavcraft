//! Unit tests for the Audition-style Mastering effect.

use std::f64::consts::TAU;

use super::super::factory_presets::factory_presets;
use super::super::{open_stream, parse_params};
use super::*;

const RATE: u32 = 48_000;

fn flat_params() -> Vec<f64> {
    parse_params(&Mastering, "low_on=0 peak_on=0 high_on=0 reverb=0 exciter=0 widener=0 maximizer=0 output_gain_db=0").unwrap()
}

fn sine(freq_hz: f64, amp: f64, frames: usize) -> Vec<f32> {
    (0..frames).map(|n| (amp * (TAU * freq_hz * n as f64 / f64::from(RATE)).sin()) as f32).collect()
}

fn rms_db(samples: &[f32]) -> f64 {
    let mean_sq = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum::<f64>() / samples.len().max(1) as f64;
    10.0 * mean_sq.max(1e-24).log10()
}

fn peak_db(samples: &[f32]) -> f64 {
    let pk = samples.iter().map(|s| f64::from(s.abs())).fold(0.0f64, f64::max);
    20.0 * pk.max(1e-12).log10()
}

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

#[test]
fn maximizer_follows_exact_makeup_and_ceiling_law() {
    for pct in [25.0, 50.0, 75.0, 100.0] {
        let a = pct / 100.0;
        let p = parse_params(&Mastering, &format!("low_on=0 peak_on=0 high_on=0 reverb=0 exciter=0 widener=0 maximizer={pct}")).unwrap();
        // Quiet sine (-30 dBFS) stays below ceiling: gains exact +18.5 * a dB.
        let quiet = sine(1000.0, 10f64.powf(-30.0 / 20.0), 8192);
        let (oq, _) = run_stereo(&p, &quiet, &quiet);
        let gain = peak_db(&oq[2048..]) - peak_db(&quiet[2048..]);
        assert!((gain - 18.5 * a).abs() < 0.05, "{pct}% makeup: got {gain}, want {}", 18.5 * a);

        // Full-scale sine (0 dBFS) hits exact ceiling -1.5 * a dBFS with clean crest factor (~3.01 dB).
        let loud = sine(1000.0, 1.0, 8192);
        let (ol, _) = run_stereo(&p, &loud, &loud);
        let pk = peak_db(&ol[2048..]);
        let crest = pk - rms_db(&ol[2048..]);
        assert!((pk - (-1.5 * a)).abs() < 0.05, "{pct}% ceiling: got {pk}, want {}", -1.5 * a);
        assert!((crest - 3.01).abs() < 0.1, "{pct}% crest factor should stay sinusoidal: {crest} dB");
    }
}

#[test]
fn reverb_and_exciter_and_output_gain_behave_as_measured() {
    // Reverb 100 %: dry sample scales to 0.85, onset appears around 23.25 ms, both L and R ring.
    let rev = parse_params(&Mastering, "low_on=0 peak_on=0 high_on=0 reverb=100 exciter=0 widener=0 maximizer=0").unwrap();
    let mut imp_l = vec![0.0f32; RATE as usize];
    let imp_r = vec![0.0f32; RATE as usize];
    imp_l[0] = 0.5;
    let (ol, or) = run_stereo(&rev, &imp_l, &imp_r);
    assert!((ol[0] - 0.5 * 0.85).abs() < 1e-5, "dry L gain: {}", ol[0] / 0.5);
    assert!(or[0].abs() < 1e-6, "dry R should be zero on L-only impulse");
    let tail_l = rms_db(&ol[2400..24_000]);
    let tail_r = rms_db(&or[2400..24_000]);
    assert!(tail_l > -60.0 && tail_r > -60.0, "reverb tail too quiet: L={tail_l}, R={tail_r}");

    // Exciter boosts high frequencies across all three modes.
    let hi = sine(8000.0, 0.1, 8192);
    for mode in 0..3 {
        let p = parse_params(&Mastering, &format!("low_on=0 peak_on=0 high_on=0 reverb=0 exciter_mode={mode} exciter=100 widener=0 maximizer=0"))
            .unwrap();
        let (out, _) = run_stereo(&p, &hi, &hi);
        let boost = rms_db(&out[2048..]) - rms_db(&hi[2048..]);
        assert!(boost > 8.0, "exciter mode {mode} 8 kHz boost: {boost} dB");
    }

    // Output gain scales linearly by exact dB.
    let og = parse_params(&Mastering, "low_on=0 peak_on=0 high_on=0 reverb=0 exciter=0 widener=0 maximizer=0 output_gain_db=-6").unwrap();
    let tone = sine(1000.0, 0.5, 2048);
    let (out, _) = run_stereo(&og, &tone, &tone);
    let delta = rms_db(&out) - rms_db(&tone);
    assert!((delta - (-6.0)).abs() < 0.01, "output gain delta: {delta} dB");
}

#[test]
fn all_factory_presets_run_finite_and_reset_deterministically() {
    let presets = factory_presets("mastering");
    assert_eq!(presets.len(), 11);
    let warm_l = sine(440.0, 0.5, 4096);
    let warm_r = sine(660.0, 0.5, 4096);
    let probe_l = sine(1000.0, 0.3, 1024);
    let probe_r = sine(1500.0, 0.3, 1024);
    for (name, params) in presets {
        let mut used = open_stream(&Mastering, &params, 2, RATE).unwrap();
        let (mut wl, mut wr) = (vec![0.0f32; warm_l.len()], vec![0.0f32; warm_r.len()]);
        used.process_block(&[&warm_l, &warm_r], &mut [&mut wl, &mut wr]);
        assert!(wl.iter().chain(&wr).all(|v| v.is_finite()), "{name}: non-finite sample");
        used.reset();
        let (mut al, mut ar) = (vec![0.0f32; probe_l.len()], vec![0.0f32; probe_r.len()]);
        used.process_block(&[&probe_l, &probe_r], &mut [&mut al, &mut ar]);

        let mut fresh = open_stream(&Mastering, &params, 2, RATE).unwrap();
        let (mut el, mut er) = (vec![0.0f32; probe_l.len()], vec![0.0f32; probe_r.len()]);
        fresh.process_block(&[&probe_l, &probe_r], &mut [&mut el, &mut er]);
        assert_eq!((al, ar), (el, er), "{name}: reset diverged from fresh stream");
    }
}

#[test]
fn extreme_sample_rates_and_non_finite_response_queries_stay_bounded() {
    let presets = crate::effects::factory_presets::factory_presets("mastering");
    let (_, warm) = presets.iter().find(|(n, _)| *n == "Warm Concert Hall").unwrap();
    for sr in [1u32, 20, 40, 41, 8_000, 192_000] {
        let mut s = crate::effects::open_stream(&Mastering, warm, 2, sr).unwrap();
        let mut in_l = vec![0.0f32; 256];
        let mut in_r = vec![0.0f32; 256];
        in_l[0] = 0.8;
        in_r[0] = -0.8;
        let (mut out_l, mut out_r) = (vec![0.0f32; 256], vec![0.0f32; 256]);
        s.process_block(&[&in_l, &in_r], &mut [&mut out_l, &mut out_r]);
        assert!(out_l.iter().chain(&out_r).all(|v| v.is_finite() && v.abs() <= 4.0), "sr={sr}");
    }
    assert_eq!(response_db(warm, f64::NAN, 48_000.0), 0.0);
    assert_eq!(response_db(warm, 1000.0, f64::NAN), 0.0);
    assert_eq!(response_db(warm, 1000.0, 20.0), 0.0);
}
