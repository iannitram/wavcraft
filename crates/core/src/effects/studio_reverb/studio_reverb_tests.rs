//! Unit tests for Audition-style Studio Reverb.

use std::f64::consts::TAU;

use super::super::factory_presets::factory_presets;
use super::super::{open_stream, parse_params};
use super::*;

const RATE: u32 = 48_000;

fn run_stereo(params: &[f64], left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut s = open_stream(&StudioReverb, params, 2, RATE).unwrap();
    let mut out_l = vec![0.0f32; left.len()];
    let mut out_r = vec![0.0f32; right.len()];
    s.process_block(&[left, right], &mut [&mut out_l, &mut out_r]);
    (out_l, out_r)
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

#[test]
fn dry_scaling_and_width_crossmix_match_audition_law() {
    let n = RATE as usize;
    let mut imp_l = vec![0.0f32; n];
    let imp_r = vec![0.0f32; n];
    imp_l[0] = 0.5;

    // Default: Dry 75 % -> dry sample 0 = 0.375.
    let def = parse_params(&StudioReverb, "").unwrap();
    let (ol, or) = run_stereo(&def, &imp_l, &imp_r);
    assert!((ol[0] - 0.375).abs() < 1e-5, "dry L: {}", ol[0]);
    assert!(or[0].abs() < 1e-6, "dry R should be zero");

    // Width = 100 %, Dry = 0 %, Wet = 100 %: L-only impulse yields zero wet energy in R.
    let w100 = parse_params(&StudioReverb, "width=100 dry=0 wet=100").unwrap();
    let (wl, wr) = run_stereo(&w100, &imp_l, &imp_r);
    assert!(rms(&wl[1500..24_000]) > 1e-4, "L wet tail should ring");
    assert!(wr.iter().all(|&v| v == 0.0), "Width=100 must keep R completely dry on L-only input");

    // Width = 0 %, Dry = 0 %, Wet = 100 %: L and R receive identical half-amplitude mono wet.
    let w0 = parse_params(&StudioReverb, "width=0 dry=0 wet=100").unwrap();
    let (ml, mr) = run_stereo(&w0, &imp_l, &imp_r);
    assert_eq!(ml, mr, "Width=0 must produce identical mono wet in L and R");
    let ratio = rms(&ml[1500..24_000]) / rms(&wl[1500..24_000]);
    assert!((ratio - 0.5).abs() < 1e-4, "Width=0 mono level should be 0.5x of Width=100, got {ratio}");
}

#[test]
fn onset_delay_scales_with_room_size_and_early_reflections_lift_wet_energy() {
    let n = RATE as usize;
    let mut imp_l = vec![0.0f32; n];
    let imp_r = vec![0.0f32; n];
    imp_l[0] = 0.5;

    let r70 = parse_params(&StudioReverb, "room_size=70 dry=0 wet=100 width=100 low_cut_hz=20 high_cut_hz=20000 early_reflections=0").unwrap();
    let (o70, _) = run_stereo(&r70, &imp_l, &imp_r);
    let first_70 = o70.iter().position(|&v| v.abs() > 1e-6).expect("onset at room_size 70");
    assert!((first_70 as isize - 1500).abs() <= 2, "Room Size 70 onset: {first_70} samples (expected 1500)");

    let r90 = parse_params(&StudioReverb, "room_size=90 dry=0 wet=100 width=100 low_cut_hz=20 high_cut_hz=20000 early_reflections=0").unwrap();
    let (o90, _) = run_stereo(&r90, &imp_l, &imp_r);
    let first_90 = o90.iter().position(|&v| v.abs() > 1e-6).expect("onset at room_size 90");
    assert!((first_90 as isize - 2000).abs() <= 2, "Room Size 90 onset: {first_90} samples (expected 2000)");

    // Early Reflections 100 % lifts wet energy substantially over 0 %.
    let er100 = parse_params(&StudioReverb, "room_size=70 dry=0 wet=100 width=100 low_cut_hz=20 high_cut_hz=20000 early_reflections=100").unwrap();
    let (o_er, _) = run_stereo(&er100, &imp_l, &imp_r);
    let lift_db = 20.0 * (rms(&o_er[1500..24_000]) / rms(&o70[1500..24_000])).log10();
    assert!(lift_db > 8.0, "ER 100% should lift wet energy over ER 0%, got {lift_db:.1} dB");
}

#[test]
fn low_and_high_cuts_and_decay_and_damping_shape_the_tail() {
    let n = RATE as usize * 3;
    let sine = |hz: f64| -> Vec<f32> {
        (0..n).map(|k| if k < RATE as usize / 5 { (0.3 * (TAU * hz * k as f64 / f64::from(RATE)).sin()) as f32 } else { 0.0 }).collect()
    };

    // Low Cut 2000 Hz strongly cuts a 100 Hz burst in the wet path.
    let low_burst = sine(100.0);
    let open = parse_params(&StudioReverb, "dry=0 wet=100 width=100 low_cut_hz=20 high_cut_hz=20000").unwrap();
    let lo_cut = parse_params(&StudioReverb, "dry=0 wet=100 width=100 low_cut_hz=2000 high_cut_hz=20000").unwrap();
    let (o_open, _) = run_stereo(&open, &low_burst, &low_burst);
    let (o_lo, _) = run_stereo(&lo_cut, &low_burst, &low_burst);
    let lo_drop = 20.0 * (rms(&o_lo[2400..24_000]) / rms(&o_open[2400..24_000])).log10();
    assert!(lo_drop < -30.0, "Low Cut 2000 Hz on 100 Hz burst: {lo_drop:.1} dB");

    // High Cut 500 Hz strongly cuts an 8 kHz burst in the wet path.
    let hi_burst = sine(8000.0);
    let hi_cut = parse_params(&StudioReverb, "dry=0 wet=100 width=100 low_cut_hz=20 high_cut_hz=500").unwrap();
    let (h_open, _) = run_stereo(&open, &hi_burst, &hi_burst);
    let (h_cut, _) = run_stereo(&hi_cut, &hi_burst, &hi_burst);
    let hi_drop = 20.0 * (rms(&h_cut[2400..24_000]) / rms(&h_open[2400..24_000])).log10();
    assert!(hi_drop < -30.0, "High Cut 500 Hz on 8 kHz burst: {hi_drop:.1} dB");

    // Longer decay rings longer; Damping 100 % darkens the HF tail compared to Damping 0 %.
    let short_p = parse_params(&StudioReverb, "dry=0 wet=100 decay_ms=500 damping=0").unwrap();
    let long_p = parse_params(&StudioReverb, "dry=0 wet=100 decay_ms=5000 damping=0").unwrap();
    let damp_p = parse_params(&StudioReverb, "dry=0 wet=100 decay_ms=2500 damping=100").unwrap();
    let bright_p = parse_params(&StudioReverb, "dry=0 wet=100 decay_ms=2500 damping=0").unwrap();
    let (s_out, _) = run_stereo(&short_p, &hi_burst, &hi_burst);
    let (l_out, _) = run_stereo(&long_p, &hi_burst, &hi_burst);
    let (d_out, _) = run_stereo(&damp_p, &hi_burst, &hi_burst);
    let (b_out, _) = run_stereo(&bright_p, &hi_burst, &hi_burst);
    assert!(rms(&l_out[RATE as usize * 2..]) > rms(&s_out[RATE as usize * 2..]) * 10.0);
    assert!(rms(&d_out[RATE as usize..RATE as usize * 2]) < rms(&b_out[RATE as usize..RATE as usize * 2]) * 0.4);
}

#[test]
fn all_15_presets_run_finite_and_reset_deterministically() {
    let presets = factory_presets("studio_reverb");
    assert_eq!(presets.len(), 15);
    let warm_l: Vec<f32> = (0..4096).map(|i| (i as f32 * 0.04).sin() * 0.4).collect();
    let warm_r: Vec<f32> = (0..4096).map(|i| (i as f32 * 0.06).cos() * 0.4).collect();
    let probe_l: Vec<f32> = (0..2048).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
    let probe_r: Vec<f32> = (0..2048).map(|i| (i as f32 * 0.07).cos() * 0.5).collect();
    for (name, params) in presets {
        let mut used = open_stream(&StudioReverb, &params, 2, RATE).unwrap();
        let (mut wl, mut wr) = (vec![0.0f32; warm_l.len()], vec![0.0f32; warm_r.len()]);
        used.process_block(&[&warm_l, &warm_r], &mut [&mut wl, &mut wr]);
        assert!(wl.iter().chain(&wr).all(|v| v.is_finite()), "{name}: non-finite sample");
        used.reset();
        let (mut al, mut ar) = (vec![0.0f32; probe_l.len()], vec![0.0f32; probe_r.len()]);
        used.process_block(&[&probe_l, &probe_r], &mut [&mut al, &mut ar]);

        let mut fresh = open_stream(&StudioReverb, &params, 2, RATE).unwrap();
        let (mut el, mut er) = (vec![0.0f32; probe_l.len()], vec![0.0f32; probe_r.len()]);
        fresh.process_block(&[&probe_l, &probe_r], &mut [&mut el, &mut er]);
        assert_eq!((al, ar), (el, er), "{name}: reset diverged from fresh stream");
    }
}

#[test]
fn extreme_sample_rates_remain_finite_and_bounded() {
    let presets = crate::effects::factory_presets::factory_presets("studio_reverb");
    let (_, great_hall) = presets.iter().find(|(n, _)| *n == "Great Hall").unwrap();
    for sr in [1u32, 20, 30, 40, 41, 8_000, 192_000, 384_000] {
        let mut s = crate::effects::open_stream(&StudioReverb, great_hall, 2, sr).unwrap();
        let mut in_l = vec![0.0f32; 256];
        let mut in_r = vec![0.0f32; 256];
        in_l[0] = 0.9;
        in_r[0] = -0.9;
        let (mut out_l, mut out_r) = (vec![0.0f32; 256], vec![0.0f32; 256]);
        s.process_block(&[&in_l, &in_r], &mut [&mut out_l, &mut out_r]);
        assert!(out_l.iter().chain(&out_r).all(|v| v.is_finite() && v.abs() <= 4.0), "sr={sr}");
    }
}
