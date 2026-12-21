//! Tests for `apply_fades` on per-channel sample buffers.

use wavcraft_core::cd::fade::{TrackFade, apply_fades};

use super::{bits, err_text, fade, near};

#[test]
fn no_fade_leaves_every_sample_bit_identical() {
    let weird = vec![0.0, -0.0, 1.0, -1.0, f32::NAN, f32::INFINITY, f32::MIN_POSITIVE / 4.0, 1e30, -0.37, 0.123_456_79, 0.5, 0.25];
    let mut chs = vec![weird.clone(), weird.iter().rev().copied().collect()];
    let before = bits(&chs);
    apply_fades(&mut chs, 44_100, &TrackFade::NONE).unwrap();
    assert_eq!(bits(&chs), before);
    apply_fades(&mut chs, 1000, &TrackFade::default()).unwrap();
    assert_eq!(bits(&chs), before);
    // A fade that rounds to 0 frames changes nothing either.
    apply_fades(&mut chs, 1000, &fade(0.0004, 0.0004)).unwrap();
    assert_eq!(bits(&chs), before);
}

#[test]
fn fade_in_scales_the_first_frames_only() {
    let mut chs = vec![vec![1.0f32; 10]];
    apply_fades(&mut chs, 10, &fade(0.4, 0.0)).unwrap();
    near(&chs[0], &[0.0, 0.25, 0.5, 0.75, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
}

#[test]
fn fade_out_scales_the_last_frames_only_and_ends_at_zero() {
    let mut chs = vec![vec![1.0f32; 10]];
    apply_fades(&mut chs, 10, &fade(0.0, 0.4)).unwrap();
    near(&chs[0], &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.75, 0.5, 0.25, 0.0]);
}

#[test]
fn both_fades_scale_the_samples_they_meet() {
    let mut chs = vec![vec![0.8f32; 10]];
    apply_fades(&mut chs, 10, &fade(0.3, 0.2)).unwrap();
    near(&chs[0], &[0.0, 0.8 / 3.0, 1.6 / 3.0, 0.8, 0.8, 0.8, 0.8, 0.8, 0.4, 0.0]);
}

#[test]
fn every_channel_gets_the_same_gains() {
    let mut chs = vec![vec![1.0f32; 10], vec![-0.5f32; 10]];
    apply_fades(&mut chs, 10, &fade(0.4, 0.2)).unwrap();
    near(&chs[0], &[0.0, 0.25, 0.5, 0.75, 1.0, 1.0, 1.0, 1.0, 0.5, 0.0]);
    near(&chs[1], &[-0.0, -0.125, -0.25, -0.375, -0.5, -0.5, -0.5, -0.5, -0.25, -0.0]);
}

#[test]
fn fades_of_half_the_track_each_meet_in_the_middle() {
    let mut chs = vec![vec![1.0f32; 10]];
    apply_fades(&mut chs, 10, &fade(0.5, 0.5)).unwrap();
    near(&chs[0], &[0.0, 0.2, 0.4, 0.6, 0.8, 0.8, 0.6, 0.4, 0.2, 0.0]);
    // An odd length: 11 frames, 5 each, the middle frame stays at full gain.
    let mut odd = vec![vec![1.0f32; 11]];
    apply_fades(&mut odd, 10, &fade(0.5, 0.5)).unwrap();
    near(&odd[0], &[0.0, 0.2, 0.4, 0.6, 0.8, 1.0, 0.8, 0.6, 0.4, 0.2, 0.0]);
}

#[test]
fn a_fade_longer_than_half_is_refused_and_nothing_changes() {
    let start = vec![vec![1.0f32; 10], vec![0.5f32; 10]];
    // Test at n-1, n and n+1 frames (half of 10 is 5).
    for (secs, ok) in [(0.4, true), (0.5, true), (0.6, false)] {
        for (i, o) in [(secs, 0.0), (0.0, secs), (secs, secs)] {
            let mut chs = start.clone();
            let r = apply_fades(&mut chs, 10, &fade(i, o));
            assert_eq!(r.is_ok(), ok, "in {i} out {o}");
            if !ok {
                assert_eq!(bits(&chs), bits(&start), "nothing changes on a refusal");
                assert!(err_text(r).contains("longer than half"));
            }
        }
    }
    // The fade-out too long after a fine fade-in: still nothing changes.
    let mut chs = start.clone();
    assert!(apply_fades(&mut chs, 10, &fade(0.5, 0.6)).is_err());
    assert_eq!(bits(&chs), bits(&start));
    // 11 frames: half is 5.
    let mut odd = vec![vec![1.0f32; 11]];
    assert!(apply_fades(&mut odd, 10, &fade(0.6, 0.0)).is_err());
    assert!(apply_fades(&mut odd, 10, &fade(0.5, 0.0)).is_ok());
}

#[test]
fn bad_inputs_are_refused_and_nothing_changes() {
    let start = vec![vec![1.0f32; 100_000]];
    let mut chs = start.clone();
    // Fields set by hand around `new`: each is refused with its own name.
    let bad_in = |v: f64| TrackFade { fade_in_secs: v, fade_out_secs: 0.0 };
    let bad_out = |v: f64| TrackFade { fade_in_secs: 0.0, fade_out_secs: v };
    for v in [31.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(err_text(apply_fades(&mut chs, 1000, &bad_in(v))).contains("fade-in"), "{v}");
        assert!(err_text(apply_fades(&mut chs, 1000, &bad_out(v))).contains("fade-out"), "{v}");
    }
    assert_eq!(bits(&chs), bits(&start));
    // Zero rate.
    assert!(err_text(apply_fades(&mut chs, 0, &fade(0.1, 0.1))).contains("sample rate must be above 0"));
    // Channels of different lengths.
    let mut uneven = vec![vec![1.0f32; 10], vec![1.0f32; 9]];
    let e = err_text(apply_fades(&mut uneven, 10, &fade(0.2, 0.2)));
    assert!(e.contains("same length"), "{e:?}");
    assert_eq!(uneven[0], vec![1.0f32; 10]);
    assert_eq!(uneven[1], vec![1.0f32; 9]);
    let mut uneven = vec![vec![1.0f32; 10], vec![1.0f32; 11]];
    assert!(apply_fades(&mut uneven, 10, &TrackFade::NONE).is_err(), "even with no fade");
}

#[test]
fn empty_inputs() {
    let mut none: Vec<Vec<f32>> = Vec::new();
    assert!(apply_fades(&mut none, 44_100, &fade(1.0, 1.0)).is_ok());
    let mut empty = vec![Vec::<f32>::new(), Vec::new()];
    assert!(apply_fades(&mut empty, 1000, &TrackFade::NONE).is_ok());
    assert!(apply_fades(&mut empty, 1000, &fade(0.001, 0.0)).is_err(), "one frame of fade does not fit an empty track");
}

#[test]
fn fade_length_follows_the_sample_rate() {
    for (rate, n) in [(48_000u32, 480usize), (44_100, 441)] {
        let mut chs = vec![vec![1.0f32; 4800]];
        apply_fades(&mut chs, rate, &fade(0.01, 0.0)).unwrap();
        assert_eq!(chs[0][0], 0.0, "{rate}");
        assert_eq!(chs[0][n], 1.0, "{rate}: the fade is {n} frames");
        assert!(chs[0][n - 1] < 1.0, "{rate}");
        assert!((chs[0][n - 1] - (n - 1) as f32 / n as f32).abs() < 1e-6, "{rate}");
        assert_eq!(chs[0][n + 1], 1.0);
    }
}
