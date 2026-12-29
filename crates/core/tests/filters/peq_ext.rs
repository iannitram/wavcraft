//! Extended Parametric EQ band, slope, gain, bypass, preset, and high-Q stability tests.

use super::{RATE, TempDir, editor, effects, rms, sine};

#[test]
fn parametric_eq_extended_bands_hp_lp_slopes_gain_bypass_and_presets() {
    use effects::{Effect, PEQ_PASS_SLOPES, ParametricEq, parametric_eq_factory_presets, parametric_eq_response_db, peq};

    let mut params: Vec<f64> = ParametricEq.parameters().iter().map(|d| d.default).collect();
    assert_eq!(params.len(), peq::COUNT);
    assert_eq!(PEQ_PASS_SLOPES.len(), 7);

    // Default curve is completely flat (0 dB across 20..20kHz).
    for hz in [30.0, 200.0, 1000.0, 8000.0, 16_000.0] {
        let db = parametric_eq_response_db(&params, hz, f64::from(RATE));
        assert!(db.abs() < 1e-3, "default curve should be flat at {hz} Hz, got {db} dB");
    }

    // Band 3 (+12 dB at 1 kHz) boosts 1 kHz; disabling band 3 bit in BAND_MASK flattens it again.
    params[peq::B3_FREQ] = 1000.0;
    params[peq::B3_GAIN] = 12.0;
    params[peq::B3_Q] = 2.0;
    let boosted = parametric_eq_response_db(&params, 1000.0, f64::from(RATE));
    assert!((boosted - 12.0).abs() < 0.25, "band 3 should boost ~12 dB at 1 kHz, got {boosted}");
    params[peq::BAND_MASK] = f64::from(peq::ALL_BANDS & !peq::BIT_B3);
    assert!(parametric_eq_response_db(&params, 1000.0, f64::from(RATE)).abs() < 1e-3);
    params[peq::BAND_MASK] = f64::from(peq::ALL_BANDS);

    // HP filter with 48 dB/Oct slope attenuates 60 Hz strongly when cutoff is 400 Hz.
    params[peq::B3_GAIN] = 0.0;
    params[peq::HP_ON] = 1.0;
    params[peq::HP_FREQ] = 400.0;
    params[peq::HP_SLOPE] = 6.0; // 48 dB/Oct
    let hp_att = parametric_eq_response_db(&params, 60.0, f64::from(RATE));
    assert!(hp_att < -40.0, "48 dB/Oct HP at 400 Hz must cut 60 Hz by >40 dB, got {hp_att}");

    // Audio processing: Ultra-Quiet mode + Master Gain (+6 dB) doubles amplitude of 1 kHz sine,
    // and master power = 0 bypasses processing identically.
    let tmp = TempDir::new("peq_ext");
    let tone = sine(1000.0, RATE as usize);
    let mut e = editor(&tmp.0, std::slice::from_ref(&tone));
    let mut stream_params: Vec<f64> = ParametricEq.parameters().iter().map(|d| d.default).collect();
    stream_params[peq::MASTER_GAIN] = 6.0;
    stream_params[peq::ULTRA_QUIET] = 1.0;
    let out_gain = {
        let mut s = ParametricEq.stream(&stream_params, 1, RATE).unwrap().unwrap();
        let mut buf = vec![0.0f32; tone.len()];
        s.process_block(&[&tone], &mut [&mut buf]);
        buf
    };
    let ratio = rms(&out_gain[RATE as usize / 4..]) / rms(&tone[RATE as usize / 4..]);
    assert!((ratio - 2.0).abs() < 0.05, "+6 dB master gain should ~2x RMS, got {ratio}");

    stream_params[peq::POWER] = 0.0;
    let out_bypass = {
        let mut s = ParametricEq.stream(&stream_params, 1, RATE).unwrap().unwrap();
        let mut buf = vec![0.0f32; tone.len()];
        s.process_block(&[&tone], &mut [&mut buf]);
        buf
    };
    assert_eq!(out_bypass, tone, "master power=0 must bypass identically");

    // Gentle (6 dB/oct, S = 0.5) vs steep (12 dB/oct, S = 1.0) high shelf at 4 kHz +6 dB:
    // gentle transitions more smoothly at 2 kHz (higher gain below fc, lower above fc near fc).
    let mut steep = ParametricEq.parameters().iter().map(|d| d.default).collect::<Vec<_>>();
    steep[peq::HIGH_FREQ] = 4000.0;
    steep[peq::HIGH_GAIN] = 6.0;
    steep[peq::SHELF_FLAGS] = 0.0;
    let mut gentle = steep.clone();
    gentle[peq::SHELF_FLAGS] = f64::from(peq::SHELF_HIGH_GENTLE);
    assert!((parametric_eq_response_db(&steep, 4000.0, f64::from(RATE)) - 3.0).abs() < 0.05);
    assert!((parametric_eq_response_db(&gentle, 4000.0, f64::from(RATE)) - 3.0).abs() < 0.05);
    assert!(parametric_eq_response_db(&gentle, 2000.0, f64::from(RATE)) > parametric_eq_response_db(&steep, 2000.0, f64::from(RATE)) + 0.5);

    // High Q (> 100) stays narrower than Q = 100 without clamping.
    let mut q100 = ParametricEq.parameters().iter().map(|d| d.default).collect::<Vec<_>>();
    q100[peq::B3_FREQ] = 1000.0;
    q100[peq::B3_GAIN] = 12.0;
    q100[peq::B3_Q] = 100.0;
    let mut q500 = q100.clone();
    q500[peq::B3_Q] = 500.0;
    assert!((parametric_eq_response_db(&q500, 1000.0, f64::from(RATE)) - 12.0).abs() < 0.1);
    assert!(parametric_eq_response_db(&q500, 1005.0, f64::from(RATE)) < parametric_eq_response_db(&q100, 1005.0, f64::from(RATE)) - 3.0);

    // All 12 Audition factory presets validate cleanly (including Rap Vocals at 21781 Hz).
    let presets = parametric_eq_factory_presets();
    assert_eq!(presets.len(), 12);
    assert!(presets.iter().any(|(n, v)| *n == "Rap Vocals" && (v[peq::HIGH_FREQ] - 21_781.0).abs() < 0.1));
    for (name, vals) in presets {
        assert_eq!(vals.len(), peq::COUNT, "preset {name} param count");
        assert!(effects::validate(&ParametricEq, &vals).is_ok(), "preset {name} must validate");
    }
    let _ = &mut e;
}

#[test]
fn parametric_eq_high_q_bells_preserve_f64_precision_and_stability() {
    use effects::{Effect, ParametricEq, open_stream, parametric_eq_response_db, peq};
    for sr in [8_000u32, 48_000, 96_000] {
        for q in [5_000.0, 10_000.0] {
            for gain in [-48.0, 48.0] {
                let mut p: Vec<f64> = ParametricEq.parameters().iter().map(|d| d.default).collect();
                p[peq::B1_FREQ] = 20.0;
                p[peq::B1_GAIN] = gain;
                p[peq::B1_Q] = q;
                let center_db = parametric_eq_response_db(&p, 20.0, f64::from(sr));
                assert!((center_db - gain).abs() < 0.05, "sr={sr} q={q} gain={gain}: got {center_db}");
                let mut stream = open_stream(&ParametricEq, &p, 1, sr).unwrap();
                let mut inp = vec![0.0f32; 2048];
                inp[0] = 0.25;
                let mut out = vec![0.0f32; 2048];
                stream.process_block(&[&inp], &mut [&mut out]);
                assert!(out.iter().all(|v| v.is_finite()), "non-finite output at sr={sr} q={q} gain={gain}");
            }
        }
    }
}
