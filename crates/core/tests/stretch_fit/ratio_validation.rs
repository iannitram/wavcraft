//! Tests for `target_frames` and `fit_ratio` validation and range limits.

use super::*;

// ---- target_frames ----

#[test]
fn frames_target_is_taken_as_is() {
    assert_eq!(target_frames(Target::Frames(24_000), RATE), Ok(24_000));
}

#[test]
fn seconds_target_is_rounded_to_the_nearest_frame() {
    assert_eq!(target_frames(Target::Seconds(1.5), RATE), Ok(72_000));
    assert_eq!(target_frames(Target::Seconds(1.0000105), RATE), Ok(48_001)); // 48000.504
    assert_eq!(target_frames(Target::Seconds(1.00001), RATE), Ok(48_000)); // 48000.48
    assert_eq!(target_frames(Target::Seconds(2.0), 44_100), Ok(88_200));
}

#[test]
fn bad_targets_are_refused() {
    for t in [
        Target::Frames(0),
        Target::Seconds(0.0),
        Target::Seconds(-1.0),
        Target::Seconds(f64::NAN),
        Target::Seconds(f64::INFINITY),
        Target::Seconds(f64::NEG_INFINITY),
    ] {
        assert!(matches!(target_frames(t, RATE), Err(FitError::BadTarget(_))), "{t:?}");
    }
}

#[test]
fn a_target_that_rounds_to_no_frames_is_refused() {
    assert!(matches!(target_frames(Target::Seconds(0.00001), RATE), Err(FitError::BadTarget(_)))); // 0.48 frames
    assert!(matches!(target_frames(Target::Seconds(1.0), 0), Err(FitError::BadTarget(_))));
}

// ---- fit_ratio ----

#[test]
fn ratio_is_target_over_current() {
    assert_eq!(fit_ratio(48_000, Target::Frames(72_000), RATE, SUPPORTED), Ok(1.5));
    assert_eq!(fit_ratio(48_000, Target::Frames(24_000), RATE, SUPPORTED), Ok(0.5));
    assert_eq!(fit_ratio(48_000, Target::Seconds(1.0), RATE, SUPPORTED), Ok(1.0));
    assert_eq!(fit_ratio(22_050, Target::Seconds(2.0), 44_100, SUPPORTED), Ok(4.0));
}

#[test]
fn empty_selection_is_refused() {
    assert_eq!(fit_ratio(0, Target::Frames(100), RATE, SUPPORTED), Err(FitError::ZeroCurrent));
}

#[test]
fn bad_target_is_refused_by_the_ratio() {
    assert!(matches!(fit_ratio(48_000, Target::Frames(0), RATE, SUPPORTED), Err(FitError::BadTarget(_))));
    assert!(matches!(fit_ratio(48_000, Target::Seconds(f64::NAN), RATE, SUPPORTED), Err(FitError::BadTarget(_))));
    assert!(matches!(fit_ratio(48_000, Target::Seconds(-2.0), RATE, SUPPORTED), Err(FitError::BadTarget(_))));
}

#[test]
fn supported_range_edges_are_allowed() {
    assert_eq!(fit_ratio(48_000, Target::Frames(480_000), RATE, SUPPORTED), Ok(10.0));
    assert_eq!(fit_ratio(480_000, Target::Frames(48_000), RATE, SUPPORTED), Ok(0.1));
}

#[test]
fn ratio_past_the_supported_range_is_refused_with_the_range() {
    for (cur, tgt) in [(48_000u64, 480_048u64), (480_000, 47_999)] {
        let e = fit_ratio(cur, Target::Frames(tgt), RATE, SUPPORTED).unwrap_err();
        assert!(matches!(e, FitError::OutOfRange { .. }), "{cur} -> {tgt}: {e:?}");
        assert!(e.to_string().contains("0.1 to 10"), "{e}");
    }
}

#[test]
fn caller_limits_narrow_the_range() {
    let narrow = FitLimits { min: 0.5, max: 2.0 };
    assert_eq!(fit_ratio(48_000, Target::Frames(96_000), RATE, narrow), Ok(2.0));
    assert_eq!(fit_ratio(48_000, Target::Frames(24_000), RATE, narrow), Ok(0.5));
    let e = fit_ratio(48_000, Target::Frames(120_000), RATE, narrow).unwrap_err();
    assert!(matches!(e, FitError::OutOfRange { .. }), "{e:?}");
    assert!(e.to_string().contains("0.5 to 2"), "{e}");
    assert!(matches!(fit_ratio(48_000, Target::Frames(23_000), RATE, narrow), Err(FitError::OutOfRange { .. })));
}

#[test]
fn limits_wider_than_supported_are_narrowed_to_supported() {
    assert_eq!(fit_ratio(48_000, Target::Frames(480_000), RATE, WIDE), Ok(10.0));
    let e = fit_ratio(48_000, Target::Frames(960_000), RATE, WIDE).unwrap_err();
    assert!(matches!(e, FitError::OutOfRange { .. }), "{e:?}");
    assert!(e.to_string().contains("0.1 to 10"), "{e}");
    assert!(matches!(fit_ratio(480_000, Target::Frames(24_000), RATE, WIDE), Err(FitError::OutOfRange { .. })));
}

#[test]
fn invalid_limits_are_refused() {
    for l in [
        FitLimits { min: f64::NAN, max: 2.0 },
        FitLimits { min: 0.5, max: f64::NAN },
        FitLimits { min: 0.5, max: f64::INFINITY },
        FitLimits { min: 0.0, max: 2.0 },
        FitLimits { min: -1.0, max: 2.0 },
        FitLimits { min: 3.0, max: 2.0 },
    ] {
        assert_eq!(fit_ratio(48_000, Target::Frames(48_000), RATE, l), Err(FitError::InvalidLimits), "{l:?}");
    }
}

#[test]
fn limits_that_miss_the_supported_range_entirely_are_refused() {
    assert_eq!(fit_ratio(48_000, Target::Frames(48_000), RATE, FitLimits { min: 20.0, max: 30.0 }), Err(FitError::InvalidLimits));
    assert_eq!(fit_ratio(48_000, Target::Frames(48_000), RATE, FitLimits { min: 0.01, max: 0.05 }), Err(FitError::InvalidLimits));
}

#[test]
fn a_huge_target_is_refused() {
    assert!(matches!(target_frames(Target::Seconds(1e300), RATE), Err(FitError::BadTarget(_))));
    assert!(matches!(target_frames(Target::Seconds(f64::MAX), RATE), Err(FitError::BadTarget(_))));
}
