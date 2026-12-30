//! Tests for `stretch_to_duration` accuracy, errors, and cancellation.

use super::*;

// ---- stretch_to_duration ----

#[test]
fn stretching_longer_hits_the_target_length_and_keeps_pitch() {
    let dir = TempDir::new("longer");
    let st = store(&dir);
    let input = vec![sine(220.0, 48_000), sine(220.0, 48_000)];
    let out = stretch_to_duration(&st, RATE, &input, Target::Seconds(1.5), SUPPORTED, &no_cancel()).unwrap();
    assert_eq!(out.len(), 2);
    for ch in &out {
        assert!((ch.len() as i64 - 72_000).unsigned_abs() <= TOLERANCE_FRAMES, "{}", ch.len());
        assert!((freq(ch) - 220.0).abs() < 4.0, "{}", freq(ch));
    }
}

#[test]
fn stretching_shorter_hits_the_target_length_and_keeps_pitch() {
    let dir = TempDir::new("shorter");
    let st = store(&dir);
    let out = stretch_to_duration(&st, RATE, &[sine(220.0, 48_000)], Target::Frames(24_000), SUPPORTED, &no_cancel()).unwrap();
    assert_eq!(out.len(), 1);
    assert!((out[0].len() as i64 - 24_000).unsigned_abs() <= TOLERANCE_FRAMES, "{}", out[0].len());
    assert!((freq(&out[0]) - 220.0).abs() < 6.0, "{}", freq(&out[0]));
}

#[test]
fn the_length_is_exact_for_an_awkward_ratio() {
    let dir = TempDir::new("awkward");
    let st = store(&dir);
    let input = vec![sine(300.0, 7_001)];
    let out = stretch_to_duration(&st, RATE, &input, Target::Frames(10_007), SUPPORTED, &no_cancel()).unwrap();
    assert_eq!(out[0].len(), 10_007);
}

#[test]
fn a_target_equal_to_the_length_returns_the_audio_unchanged() {
    let dir = TempDir::new("same");
    let st = store(&dir);
    let input = vec![sine(220.0, 4_800), sine(330.0, 4_800)];
    let out = stretch_to_duration(&st, RATE, &input, Target::Frames(4_800), SUPPORTED, &no_cancel()).unwrap();
    assert_eq!(out, input);
}

#[test]
fn ratio_out_of_range_is_refused_before_any_work() {
    let dir = TempDir::new("range");
    let st = store(&dir);
    let input = vec![sine(220.0, 4_800)];
    let r = stretch_to_duration(&st, RATE, &input, Target::Frames(4_800 * 11), SUPPORTED, &no_cancel());
    assert!(matches!(r, Err(FitError::OutOfRange { .. })), "{r:?}");
    let r = stretch_to_duration(&st, RATE, &input, Target::Frames(9_600), FitLimits { min: 0.5, max: 1.5 }, &no_cancel());
    assert!(matches!(r, Err(FitError::OutOfRange { .. })), "{r:?}");
}

#[test]
fn bad_target_and_bad_limits_are_refused_for_a_buffer() {
    let dir = TempDir::new("bad");
    let st = store(&dir);
    let input = vec![sine(220.0, 4_800)];
    let r = stretch_to_duration(&st, RATE, &input, Target::Seconds(f64::NAN), SUPPORTED, &no_cancel());
    assert!(matches!(r, Err(FitError::BadTarget(_))), "{r:?}");
    let r = stretch_to_duration(&st, RATE, &input, Target::Frames(100), FitLimits { min: 2.0, max: 1.0 }, &no_cancel());
    assert_eq!(r, Err(FitError::InvalidLimits));
}

#[test]
fn bad_buffers_are_refused() {
    let dir = TempDir::new("buffers");
    let st = store(&dir);
    let t = Target::Frames(100);
    let r = stretch_to_duration(&st, RATE, &[], t, SUPPORTED, &no_cancel());
    assert!(matches!(r, Err(FitError::BadInput(_))), "{r:?}");
    let r = stretch_to_duration(&st, RATE, &[vec![0.0; 100], vec![0.0; 99]], t, SUPPORTED, &no_cancel());
    assert!(matches!(r, Err(FitError::BadInput(_))), "{r:?}");
    let r = stretch_to_duration(&st, RATE, &[Vec::new()], t, SUPPORTED, &no_cancel());
    assert_eq!(r, Err(FitError::ZeroCurrent));
}

#[test]
fn a_cancelled_stretch_reports_cancelled() {
    let dir = TempDir::new("cancel");
    let st = store(&dir);
    let cancel = AtomicBool::new(true);
    let r = stretch_to_duration(&st, RATE, &[sine(220.0, 4_800)], Target::Frames(9_600), SUPPORTED, &cancel);
    assert_eq!(r, Err(FitError::Cancelled));
}
