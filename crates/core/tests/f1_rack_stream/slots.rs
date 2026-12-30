//! Streamability refusal checks and slot-menu offline-vs-rack parity tests.

use super::{RATE, RackProcessor, effects, max_diff, offline, pink, rack_for, through_rack};

#[test]
fn f1_open_stream_refuses_effects_that_cannot_stream() {
    for id in effects::NO_STREAM {
        let e = effects::find(id).unwrap();
        match effects::open_stream(e, &effects::parse_params(e, "").unwrap(), 1, RATE) {
            Ok(_) => panic!("{id} opened a stream"),
            Err(m) => assert!(m.contains("cannot run in the Effects Rack"), "{id}: {m}"),
        }
    }
    let n = effects::find("normalize").unwrap();
    assert!(effects::open_stream(n, &effects::parse_params(n, "").unwrap(), 1, RATE).is_err());
    for id in ["invert", "gain", "dynamics", "parametric_eq"] {
        let e = effects::find(id).unwrap();
        assert!(effects::open_stream(e, &effects::parse_params(e, "").unwrap(), 1, RATE).is_ok(), "{id}");
    }
    assert!(RackProcessor::new(&rack_for("normalize", ""), 1, RATE).is_err());
}

/// Settings that make each slot effect change the audio. Some pass audio through at their
/// defaults (Gain, Parametric EQ, Amplify, Channel Mixer, Single-band Compressor, Stereo
/// Expander, and Dynamics, Dynamics Processing and Guitar Suite, whose sections are off or
/// neutral; the Hard Limiter stays under its ceiling), so they get a setting that changes it. Channel Mixer needs two channels: with one it passes audio through by design.
fn slot_args(id: &str) -> &'static str {
    match id {
        "gain" => "gain_db=-6",
        "parametric_eq" => "mid1_gain_db=6",
        "amplify" => "left_db=3",
        "channel_mixer" => "l_from_r=50",
        "dynamics" => "comp_on=on comp_ratio=3",
        "delay" => "left_ms=20 left_mix=50",
        "guitar_suite" => "dist_bypass=off dist_amount=50",
        "single_band_compressor" | "tube_compressor" => "threshold_db=-30 ratio=4",
        "dynamics_processing" => "lookahead_ms=0 t1_db=-30 s0_type=1 s0_ratio=4",
        "hard_limiter" => "boost_db=20",
        "stereo_expander" => "expand=200",
        "fft_filter" => "p1_db=-6 p2_db=-6",
        "distortion" => "pos_points=3 p2_in=-30 p2_out=-10 p3_in=0 p3_out=0",
        "graphic_phase_shifter" => "p1_deg=90 p2_deg=90",
        _ => "",
    }
}

#[test]
fn f1_every_slot_menu_effect_changes_audio_like_offline() {
    let list: Vec<_> = effects::listed(false).map(|(_, e)| e).filter(|e| effects::can_stream(*e)).collect();
    assert!(list.len() >= 10, "{}", list.len());
    let mono = vec![pink(48_000, 1)];
    let stereo = vec![pink(48_000, 1), pink(48_000, 2)];
    for e in list {
        let id = e.id();
        let args = slot_args(id);
        let input = if matches!(id, "channel_mixer" | "stereo_expander" | "center_channel") { &stereo } else { &mono };
        let want = offline(id, args, input);
        let mut got = through_rack(id, args, input, 1024);
        // The Hard Limiter looks ahead 7 ms and the compressors 1 ms: the rack delays by that
        // much, the offline run reads ahead instead. Line the rack's output up; its last frames
        // are still in the delay line, so those come from the offline run.
        let lag = match id {
            "hard_limiter" => 336,
            "single_band_compressor" | "tube_compressor" | "vocal_enhancer" => 48,
            // FFT Size 2048: a block as long as the taps, and half of them.
            "fft_filter" => 3072,
            // One block: 54.9 % of FFT Size 8192.
            "center_channel" => 4496,
            // FFT Size 4096: 1024 taps, a 1024-frame block and half the taps.
            "graphic_phase_shifter" => 1536,
            _ => 0,
        };
        if lag > 0 {
            for (ch, w) in got.iter_mut().zip(&want) {
                ch.drain(..lag);
                ch.extend_from_slice(&w[w.len() - lag..]);
            }
        }
        for (c, ch) in got.iter().enumerate() {
            assert!(ch.iter().all(|v| v.is_finite()), "{id}: channel {c} has a non-finite sample");
        }
        for c in 0..got.len() {
            let d = max_diff(&got[c], &want[c]);
            assert!(d <= 1e-6, "{id} {args:?}: channel {c} differs from effects::apply by {d}");
        }
        let moved = max_diff(&got[0], &input[0]);
        assert!(moved > 1e-3, "{id} {args:?}: passes audio through (max change {moved})");
        if id == "invert" {
            assert!((0..100).all(|i| got[0][i] == -input[0][i]), "invert does not negate");
        }
    }
}
