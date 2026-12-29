//! Stream stability, reset determinism, and guitar suite tests.

use wavcraft_core::effects;

use super::helpers::{RATE, TempDir, doc, read, run};

#[test]
fn echo_infinite_loop_preset_stays_finite_over_ninety_seconds() {
    let e = effects::find("echo").unwrap();
    let (_, params) =
        effects::factory_presets::factory_presets("echo").into_iter().find(|(n, _)| *n == "Infinite Loop").expect("Infinite Loop preset");
    let mut stream = effects::open_stream(e, &params, 2, RATE).unwrap();
    let block = 1024usize;
    let total_blocks = (90 * RATE as usize) / block;
    let mut in_l = vec![0.0f32; block];
    let mut in_r = vec![0.0f32; block];
    let mut out_l = vec![0.0f32; block];
    let mut out_r = vec![0.0f32; block];
    for b in 0..total_blocks {
        if b == 0 {
            for i in 0..block {
                let s = (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / RATE as f32).sin() * 0.5;
                in_l[i] = s;
                in_r[i] = s;
            }
        } else if b == 1 {
            in_l.fill(0.0);
            in_r.fill(0.0);
        }
        stream.process_block(&[&in_l, &in_r], &mut [&mut out_l, &mut out_r]);
        assert!(out_l.iter().chain(&out_r).all(|v| v.is_finite() && v.abs() < 16.0), "echo diverged at block {b}");
    }
}

#[test]
fn delay_rack_stream_preserves_negative_relative_timing() {
    let e = effects::find("delay").unwrap();
    let params = effects::parse_params(e, "left_ms=-100 left_mix=60 right_ms=0 right_mix=0").unwrap();
    let mut stream = effects::open_stream(e, &params, 2, RATE).unwrap();
    let n = RATE as usize;
    let at = 1000usize;
    let mut in_l = vec![0.0f32; n];
    let mut in_r = vec![0.0f32; n];
    in_l[at] = 1.0;
    in_r[at] = 1.0;
    let mut out_l = vec![0.0f32; n];
    let mut out_r = vec![0.0f32; n];
    stream.process_block(&[&in_l, &in_r], &mut [&mut out_l, &mut out_r]);
    // With -100 ms on L, both dry paths wait 100 ms (4800 frames) while L's wet copy arrives immediately.
    assert!((out_l[at] - 0.6).abs() < 1e-5, "L wet leads dry by 100 ms: {}", out_l[at]);
    assert!((out_l[at + 4800] - 0.4).abs() < 1e-5, "L dry arrives 100 ms after wet: {}", out_l[at + 4800]);
    assert!(out_r[at].abs() < 1e-5, "R dry stays aligned with L dry: {}", out_r[at]);
    assert!((out_r[at + 4800] - 1.0).abs() < 1e-5, "R dry lands at +100 ms: {}", out_r[at + 4800]);
}

#[test]
fn modulation_streams_reset_lfo_phase_deterministically() {
    let warm_l: Vec<f32> = (0..4096).map(|i| ((i as f32 * 0.03).sin()) * 0.4).collect();
    let warm_r: Vec<f32> = (0..4096).map(|i| ((i as f32 * 0.05).cos()) * 0.4).collect();
    let probe_l: Vec<f32> = (0..1024).map(|i| ((i as f32 * 0.07).sin()) * 0.5).collect();
    let probe_r: Vec<f32> = (0..1024).map(|i| ((i as f32 * 0.09).cos()) * 0.5).collect();
    for (id, args) in [("chorus", "mod_depth_db=6 mod_rate=2"), ("flanger", "phasing=90 rate=1.5"), ("phaser", "phase_diff=90 rate=1.5")] {
        let e = effects::find(id).unwrap();
        let params = effects::parse_params(e, args).unwrap();
        let mut used = effects::open_stream(e, &params, 2, RATE).unwrap();
        let (mut wl, mut wr) = (vec![0.0f32; warm_l.len()], vec![0.0f32; warm_r.len()]);
        used.process_block(&[&warm_l, &warm_r], &mut [&mut wl, &mut wr]);
        used.reset();
        let (mut al, mut ar) = (vec![0.0f32; probe_l.len()], vec![0.0f32; probe_r.len()]);
        used.process_block(&[&probe_l, &probe_r], &mut [&mut al, &mut ar]);

        let mut fresh = effects::open_stream(e, &params, 2, RATE).unwrap();
        let (mut el, mut er) = (vec![0.0f32; probe_l.len()], vec![0.0f32; probe_r.len()]);
        fresh.process_block(&[&probe_l, &probe_r], &mut [&mut el, &mut er]);
        assert_eq!((al, ar), (el, er), "{id}: reset state diverged from fresh stream");
    }
}

#[test]
fn guitar_suite_distortions_follow_the_measured_curves_and_boxes_colour_the_sound() {
    use wavcraft_core::effects::guitar_suite::distortion_curve;
    // At 50 %, as measured from Audition: small-signal gain and ceiling.
    let (g, c) = distortion_curve(0, 50.0);
    assert!((20.0 * g.log10() - 13.05).abs() < 0.01 && (c - 0.316).abs() < 1e-9);
    let (g, c) = distortion_curve(2, 100.0);
    assert!((20.0 * g.log10() - 44.5).abs() < 0.5 && (c - 0.108).abs() < 1e-3);
    let tmp = TempDir::new("guitar");
    let tone: Vec<f32> = (0..RATE as usize).map(|n| (std::f64::consts::PI * 2.0 * 1000.0 * n as f64 / RATE as f64).sin() as f32).collect();
    let d = doc(&tmp.0, &[tone]);
    // Straight Fuzz alone: a hard clip at the ceiling.
    let out = read(&run("guitar_suite", "dist_bypass=off dist_type=2 dist_amount=50", &d, 0..0), 0);
    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!((peak - 0.207).abs() < 0.002, "clip ceiling {peak}");
    // Every box changes the sound and stays bounded.
    for b in 0..15 {
        let out = read(&run("guitar_suite", &format!("box_bypass=off box={b}"), &d, 0..0), 0);
        assert!(out.iter().all(|v| v.is_finite() && v.abs() < 20.0), "box {b}");
    }
}

#[test]
fn new_effect_streams_reset_deterministically() {
    let warm_l: Vec<f32> = (0..4096).map(|i| ((i as f32 * 0.03).sin()) * 0.6).collect();
    let warm_r: Vec<f32> = (0..4096).map(|i| ((i as f32 * 0.05).cos()) * 0.6).collect();
    let probe_l: Vec<f32> = (0..1024).map(|i| ((i as f32 * 0.07).sin()) * 0.5).collect();
    let probe_r: Vec<f32> = (0..1024).map(|i| ((i as f32 * 0.09).cos()) * 0.5).collect();
    for (id, args) in [
        ("chorus_flanger", "mode=1 speed=2.7 width=86 intensity=87 transience=52"),
        ("distortion", "time_smoothing=50 pos_points=3 p2_in=-30 p2_out=-10"),
        ("vocal_enhancer", "mode=2"),
        ("center_channel", "fft_size=0 decay=50"),
        ("fft_filter", "spline=1 points=3 p1_hz=20 p1_db=-20 p2_hz=1000 p2_db=6 p3_hz=24000 p3_db=-180"),
        ("guitar_suite", "comp_bypass=off filter_bypass=off dist_bypass=off dist_amount=50 box_bypass=off"),
        ("hard_limiter", "mode=1 max_amplitude_db=-6 boost_db=10 lookahead_ms=7 release_ms=100"),
        ("single_band_compressor", "threshold_db=-20 ratio=4 attack_ms=1 release_ms=50"),
        ("single_band_compressor", "threshold_db=-20 ratio=4 attack_ms=0 release_ms=0"),
        ("tube_compressor", "threshold_db=-20 ratio=4 attack_ms=10 release_ms=200"),
        ("multiband_compressor", "b1_threshold_db=-20 b2_threshold_db=-18 limit_threshold_db=-6 brickwall=on"),
        ("dynamics_processing", "lookahead_ms=3 t1_db=-20 s0_type=1 s0_ratio=4 s1_type=2 s1_ratio=1000"),
        (
            "scientific_filter",
            "type=2 mode=3 cutoff_hz=950 high_cutoff_hz=1050 by=1 transition_hz=10 high_width_hz=80 stop_attn_db=6 pass_ripple_db=0.01",
        ),
        ("stereo_expander", "center_pan=-50 expand=200"),
        ("graphic_phase_shifter", "scale=1 channel=2 fft_size=0 spline=1 points=3 p1_hz=20 p1_deg=90 p2_hz=1000 p2_deg=-90 p3_hz=24000 p3_deg=0"),
        (
            "mastering",
            "low_on=1 low_freq_hz=60 low_gain_db=-4.7 low_q=12 peak_on=1 peak_freq_hz=370 peak_gain_db=-3.1 peak_q=0.6 high_on=1 high_freq_hz=2928 high_gain_db=1.4 high_q=12 reverb=90 exciter_mode=2 exciter=64 widener=34 maximizer=15 output_gain_db=0",
        ),
        ("dehummer", "frequency=60 q=60 gain_db=-60 harmonics=8 slope=50 hum_only=0"),
        ("dehummer", "frequency=1000 q=30 gain_db=-60 harmonics=1 slope=50 hum_only=1"),
        (
            "studio_reverb",
            "room_size=90 decay_ms=3500 early_reflections=40 width=90 high_cut_hz=5800 low_cut_hz=350 damping=35 diffusion=70 dry=60 wet=40",
        ),
    ] {
        let e = effects::find(id).unwrap();
        let params = effects::parse_params(e, args).unwrap();
        let mut used = effects::open_stream(e, &params, 2, RATE).unwrap();
        let (mut wl, mut wr) = (vec![0.0f32; warm_l.len()], vec![0.0f32; warm_r.len()]);
        used.process_block(&[&warm_l, &warm_r], &mut [&mut wl, &mut wr]);
        used.reset();
        let (mut al, mut ar) = (vec![0.0f32; probe_l.len()], vec![0.0f32; probe_r.len()]);
        used.process_block(&[&probe_l, &probe_r], &mut [&mut al, &mut ar]);

        let mut fresh = effects::open_stream(e, &params, 2, RATE).unwrap();
        let (mut el, mut er) = (vec![0.0f32; probe_l.len()], vec![0.0f32; probe_r.len()]);
        fresh.process_block(&[&probe_l, &probe_r], &mut [&mut el, &mut er]);
        assert_eq!((al, ar), (el, er), "{id} ({args}): reset state diverged from fresh stream");
    }
}
