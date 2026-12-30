//! Video frame-rate constants, display formats, ratio/fps mapping, and tolerance tests.

use super::*;

#[test]
fn constants_are_what_the_docs_say() {
    assert_eq!(RATE_TOLERANCE, 0.125);
    assert_eq!(MAX_SECONDS, 360_000.0);
    assert_eq!(SNAP_SAMPLE_RATE, 96_000);
}

#[test]
fn each_rate_has_its_display_format() {
    assert_eq!(time_format_for(SmpteRate::Fps24), TimeFormat::Smpte24);
    assert_eq!(time_format_for(SmpteRate::Fps25), TimeFormat::Smpte25);
    assert_eq!(time_format_for(SmpteRate::Fps2997Df), TimeFormat::Smpte2997Df);
    assert_eq!(time_format_for(SmpteRate::Fps2997Ndf), TimeFormat::Smpte2997Ndf);
    assert_eq!(time_format_for(SmpteRate::Fps30), TimeFormat::Smpte30);
    assert_eq!(time_format_for(SmpteRate::Fps5994), TimeFormat::Smpte5994);
    for rate in SmpteRate::ALL {
        assert_eq!(time_format_for(rate).smpte(), Some(rate), "{rate:?}");
    }
}

#[test]
fn ratios_map_to_the_nearest_offered_rate() {
    let cases = [
        (24, 1, SmpteRate::Fps24),
        (24_000, 1001, SmpteRate::Fps24),
        (25, 1, SmpteRate::Fps25),
        (30_000, 1001, SmpteRate::Fps2997Df),
        (30, 1, SmpteRate::Fps30),
        (60_000, 1001, SmpteRate::Fps5994),
        (60, 1, SmpteRate::Fps5994),
        (48, 2, SmpteRate::Fps24),
    ];
    for (i, (num, den, want)) in cases.into_iter().enumerate() {
        assert_eq!(rate_from_ratio(num, den), Ok(want), "case {i}: {num}/{den}");
    }
}

#[test]
fn ratios_that_cannot_be_a_rate_are_refused() {
    assert_eq!(msg(rate_from_ratio(24, 0)), "the frame rate denominator is 0");
    assert_eq!(msg(rate_from_ratio(0, 0)), "the frame rate denominator is 0", "the denominator is checked first");
    assert_eq!(msg(rate_from_ratio(0, 1)), "the frame rate is 0");
    assert_eq!(msg(rate_from_ratio(1, 1)), too_far("1"));
    assert_eq!(msg(rate_from_ratio(50, 1)), too_far("50"));
    assert_eq!(msg(rate_from_ratio(120, 1)), too_far("120"));
    assert_eq!(msg(rate_from_ratio(1, 1_000_000)), too_far("0.000001"));
    assert_eq!(msg(rate_from_ratio(u32::MAX, 1)), too_far("4294967295"));
}

#[test]
fn fps_that_is_not_a_number_or_not_positive_is_refused() {
    let not_finite = "the frame rate is not a finite number";
    assert_eq!(msg(rate_from_fps(f64::NAN)), not_finite);
    assert_eq!(msg(rate_from_fps(f64::INFINITY)), not_finite);
    assert_eq!(msg(rate_from_fps(f64::NEG_INFINITY)), not_finite);
    assert_eq!(msg(rate_from_fps(0.0)), "the frame rate must be above 0 (got 0)");
    assert_eq!(msg(rate_from_fps(-0.0)), "the frame rate must be above 0 (got -0)");
    assert_eq!(msg(rate_from_fps(-24.0)), "the frame rate must be above 0 (got -24)");
    assert_eq!(msg(rate_from_fps(-0.5)), "the frame rate must be above 0 (got -0.5)");
}

#[test]
fn the_tolerance_is_checked_at_n_minus_1_n_and_n_plus_1() {
    // 0.125 fps is exact in binary, so the edge itself is well defined: it is still accepted.
    let cases = [
        (23.874, false),
        (23.875, true),
        (23.876, true),
        (24.124, true),
        (24.125, true),
        (24.126, false),
        (24.874, false),
        (24.875, true),
        (24.876, true),
        (25.124, true),
        (25.125, true),
        (25.126, false),
        (30.124, true),
        (30.125, true),
        (30.126, false),
        (29.845, false),
        (29.846, true),
        (60.064, true),
        (60.065, true),
        (60.066, false),
        (59.815, false),
        (59.816, true),
    ];
    for (i, (fps, ok)) in cases.into_iter().enumerate() {
        let r = rate_from_fps(fps);
        assert_eq!(r.is_ok(), ok, "case {i}: {fps} fps gave {r:?}");
        if !ok {
            assert_eq!(msg(r), too_far(&fps.to_string()), "case {i}");
        }
    }
}

#[test]
fn fps_picks_the_closer_offered_rate() {
    let cases = [
        (23.976, SmpteRate::Fps24),
        (24.0, SmpteRate::Fps24),
        (24.99, SmpteRate::Fps25),
        (25.0, SmpteRate::Fps25),
        (29.97, SmpteRate::Fps2997Df),
        (29.98, SmpteRate::Fps2997Df),
        (29.985, SmpteRate::Fps2997Df),
        (29.986, SmpteRate::Fps30),
        (30.0, SmpteRate::Fps30),
        (59.94, SmpteRate::Fps5994),
        (60.0, SmpteRate::Fps5994),
    ];
    for (i, (fps, want)) in cases.into_iter().enumerate() {
        assert_eq!(rate_from_fps(fps), Ok(want), "case {i}: {fps} fps");
    }
}

#[test]
fn exactly_29_97_goes_to_drop_frame_the_first_of_the_two() {
    assert_eq!(rate_from_fps(30_000.0 / 1001.0), Ok(SmpteRate::Fps2997Df));
    assert_eq!(rate_from_ratio(30_000, 1001), Ok(SmpteRate::Fps2997Df));
}

#[test]
fn the_ratio_and_the_fps_forms_agree() {
    for (i, (num, den)) in
        [(24, 1), (24_000, 1001), (25, 1), (30_000, 1001), (30, 1), (60_000, 1001), (60, 1), (1, 1), (50, 1)].into_iter().enumerate()
    {
        let from_fps = rate_from_fps(f64::from(num) / f64::from(den));
        assert_eq!(rate_from_ratio(num, den), from_fps, "case {i}: {num}/{den}");
    }
}
