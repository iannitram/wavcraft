//! Streaming filter and Dynamics parity/reset/channel-isolation tests for the Effects Rack.

use super::{CASES, FRAMES, RATE, RackProcessor, burst, effects, max_diff, offline, pink, rack_for, run_blocks, sine, through_rack};

#[test]
fn f1_rack_filters_match_offline_apply() {
    let input = vec![pink(FRAMES, 1)];
    for (id, args) in CASES {
        let want = offline(id, args, &input);
        for block in [64, 1024] {
            let got = through_rack(id, args, &input, block);
            assert_eq!(got[0].len(), want[0].len(), "{id} at block {block}");
            let d = max_diff(&got[0], &want[0]);
            assert!(d <= 1e-6, "{id} at block {block}: differs from effects::apply by {d}");
            let moved = max_diff(&got[0], &input[0]);
            assert!(moved > 1e-3, "{id} at block {block}: passes audio through (max change {moved})");
        }
    }
}

#[test]
fn f1_rack_filters_reset_matches_a_new_rack() {
    let warm = vec![pink(4096, 2)];
    let probe = vec![pink(FRAMES, 1)[..512].to_vec()];
    for (id, args) in CASES {
        let cfg = rack_for(id, args);
        let mut used = RackProcessor::new(&cfg, 1, RATE).unwrap();
        let mut w = warm.clone();
        run_blocks(&mut used, &mut w, 1024);
        used.reset();
        let mut after = probe.clone();
        run_blocks(&mut used, &mut after, 512);

        let mut fresh = RackProcessor::new(&cfg, 1, RATE).unwrap();
        let mut expected = probe.clone();
        run_blocks(&mut fresh, &mut expected, 512);
        assert_eq!(after, expected, "{id}: reset state differs from a new rack");
    }
}

#[test]
fn f1_rack_filters_keep_channels_apart() {
    let left = pink(FRAMES, 1);
    let stereo = vec![left.clone(), vec![0.0f32; FRAMES]];
    for (id, args) in CASES {
        let got = through_rack(id, args, &stereo, 1024);
        assert!(got[1].iter().all(|&v| v == 0.0), "{id}: the silent channel picked up signal");
        let want = offline(id, args, std::slice::from_ref(&left));
        let d = max_diff(&got[0], &want[0]);
        assert!(d <= 1e-6, "{id}: left channel differs from the mono result by {d}");
    }
}

#[test]
fn f1_rack_dynamics_matches_offline_apply() {
    let input = vec![burst()];
    // The expander, compressor and limiter on (Audition's sections are off by default).
    const ON: &str =
        "comp_on=on expand_on=on limit_on=on gate_db=-60 expand_ratio=2 comp_ratio=3 knee_db=6 attack_ms=5 release_ms=100 limit_release_ms=100";
    for extra in ["lookahead_ms=0", "lookahead_ms=3 attack_ms=2 release_ms=30 makeup_db=3"] {
        let args = &format!("{ON} {extra}");
        let want = offline("dynamics", args, &input);
        for block in [64, 1024] {
            let got = through_rack("dynamics", args, &input, block);
            assert!(got[0].iter().all(|v| v.is_finite()), "{args}, block {block}: the rack gave a non-finite sample");
            let d = max_diff(&got[0], &want[0]);
            assert!(d <= 1e-6, "{args}, block {block}: worst difference from effects::apply {d}");
            let peak = got[0][24_000..48_000].iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak < 0.45, "{args}, block {block}: the rack passed the audio through (peak {peak})");
        }
    }
}

#[test]
fn f1_rack_dynamics_reset_matches_a_new_rack() {
    let cfg = rack_for("dynamics", "lookahead_ms=3");
    let quiet = vec![sine(10f64.powf(-40.0 / 20.0), 2_048)];
    let mut used = RackProcessor::new(&cfg, 1, RATE).unwrap();
    let mut loud = vec![sine(10f64.powf(-6.0 / 20.0), 48_000)];
    run_blocks(&mut used, &mut loud, 1024);
    used.reset();
    let mut after = quiet.clone();
    run_blocks(&mut used, &mut after, 1024);
    assert_ne!(after, quiet, "the rack passed the audio through");
    // 3 ms at 48 kHz is 144 frames of delay line, which reset must have cleared.
    assert!(after[0][..144].iter().all(|v| *v == 0.0), "the delay line was not cleared");

    let mut fresh = RackProcessor::new(&cfg, 1, RATE).unwrap();
    let mut expected = quiet.clone();
    run_blocks(&mut fresh, &mut expected, 1024);
    assert_eq!(after, expected, "reset state differs from a new rack");
}

#[test]
fn f1_rack_dynamics_does_not_allocate_on_wrong_channel_count() {
    // A test cannot count allocations; the check is the behaviour: a wrong channel count is
    // copied through, and the stream never builds an error for it.
    let e = effects::find("dynamics").unwrap();
    let mut s = effects::open_stream(e, &effects::parse_params(e, "").unwrap(), 1, RATE).unwrap();
    let a = vec![0.25f32; 256];
    let mut o1 = vec![0.0f32; 256];
    let mut o2 = vec![0.0f32; 256];
    s.process_block(&[&a, &a], &mut [&mut o1, &mut o2]);
    assert_eq!(o1, a);
    assert_eq!(o2, a);
    // One input, two outputs: the output count is wrong too, and o1 must still be the input.
    let mut p1 = vec![0.0f32; 256];
    let mut p2 = vec![0.0f32; 256];
    s.process_block(&[&a], &mut [&mut p1, &mut p2]);
    assert_eq!(p1, a);
}
