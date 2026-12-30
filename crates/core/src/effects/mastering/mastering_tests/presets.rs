//! Tests for Mastering maximizer, reverb, exciter, factory presets, and boundary sample rates.

use super::*;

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
