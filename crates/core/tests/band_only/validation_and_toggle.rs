//! Band validation, filter-design section counts, and [`BandOnly`] toggle tests.

use super::*;

#[test]
fn validate_accepts_good_bands() {
    assert_eq!(validate_band(1000.0, 4000.0, SR), Ok(()));
    assert_eq!(validate_band(0.0, 24000.0, SR), Ok(()));
    assert_eq!(validate_band(100.0, 200.0, SR), Ok(()));
}

#[test]
fn validate_rejects_low_not_below_high() {
    assert_eq!(validate_band(3000.0, 1000.0, SR), Err(BandError::LowNotBelowHigh));
    assert_eq!(validate_band(1000.0, 1000.0, SR), Err(BandError::LowNotBelowHigh));
}

#[test]
fn validate_rejects_out_of_range() {
    assert_eq!(validate_band(-1.0, 1000.0, SR), Err(BandError::OutOfRange));
    assert_eq!(validate_band(1000.0, 30000.0, SR), Err(BandError::OutOfRange));
    assert_eq!(validate_band(1000.0, 24000.5, SR), Err(BandError::OutOfRange));
}

#[test]
fn validate_rejects_non_finite_edges() {
    assert_eq!(validate_band(f64::NAN, 1000.0, SR), Err(BandError::NotFinite));
    assert_eq!(validate_band(100.0, f64::INFINITY, SR), Err(BandError::NotFinite));
    assert_eq!(validate_band(f64::NEG_INFINITY, 1000.0, SR), Err(BandError::NotFinite));
}

#[test]
fn validate_rejects_bad_sample_rate() {
    assert_eq!(validate_band(100.0, 200.0, 0.0), Err(BandError::InvalidSampleRate));
    assert_eq!(validate_band(100.0, 200.0, -48000.0), Err(BandError::InvalidSampleRate));
    assert_eq!(validate_band(100.0, 200.0, f64::NAN), Err(BandError::InvalidSampleRate));
}

#[test]
fn design_counts_sections_by_order_and_open_edges() {
    // Butterworth order 4 is two sections; order 2 is one; order 3 is a first-order plus a second-order section.
    assert_eq!(design_band(1000.0, 4000.0, SR, 4).map(|s| s.len()), Ok(4));
    assert_eq!(design_band(1000.0, 4000.0, SR, 2).map(|s| s.len()), Ok(2));
    assert_eq!(design_band(1000.0, 4000.0, SR, 3).map(|s| s.len()), Ok(4));
    assert_eq!(design_band(0.0, 4000.0, SR, 4).map(|s| s.len()), Ok(2));
    assert_eq!(design_band(1000.0, 24000.0, SR, 4).map(|s| s.len()), Ok(2));
    assert_eq!(design_band(0.0, 24000.0, SR, 4).map(|s| s.len()), Ok(0));
}

#[test]
fn design_puts_highpass_sections_before_lowpass_sections() {
    // The first section of a highpass has a zero at DC (b0 + b1 + b2 = 0); a lowpass section does not.
    let sections = design_band(1000.0, 4000.0, SR, 2).unwrap_or_default();
    assert_eq!(sections.len(), 2);
    assert!((sections[0].b0 + sections[0].b1 + sections[0].b2).abs() < 1e-9);
    assert!((sections[1].b0 + sections[1].b1 + sections[1].b2).abs() > 1e-4);
}

#[test]
fn zero_order_is_an_error() {
    assert_eq!(design_band(1000.0, 4000.0, SR, 0).map(|s| s.len()), Err(BandError::ZeroOrder));
    assert_eq!(band_filter(&[0.1, 0.2], 1000.0, 4000.0, SR, 0), Err(BandError::ZeroOrder));
}

#[test]
fn bad_band_is_an_error_from_design_and_filter() {
    assert_eq!(design_band(3000.0, 1000.0, SR, 4).map(|s| s.len()), Err(BandError::LowNotBelowHigh));
    assert_eq!(band_filter(&[0.1], 3000.0, 1000.0, SR, 4), Err(BandError::LowNotBelowHigh));
    assert_eq!(band_filter(&[0.1], 100.0, 200.0, 0.0, 4), Err(BandError::InvalidSampleRate));
}

#[test]
fn new_toggle_is_disabled_and_keeps_the_band() {
    let t = BandOnly::new(1000.0, 4000.0);
    assert!(!t.enabled);
    assert_eq!(t.low_hz, 1000.0);
    assert_eq!(t.high_hz, 4000.0);
}

#[test]
fn disabled_toggle_returns_the_input_even_for_a_bad_band() {
    let input = sine(250.0, 0.5);
    let t = BandOnly::new(1000.0, 4000.0);
    assert_eq!(t.process(&input, SR, 4), Ok(input.clone()));
    let bad = BandOnly::new(3000.0, 1000.0);
    assert_eq!(bad.process(&input, SR, 4), Ok(input));
}

#[test]
fn enabled_toggle_matches_band_filter() {
    let input = sine(2000.0, 0.4);
    let mut t = BandOnly::new(1000.0, 4000.0);
    t.enabled = true;
    assert_eq!(t.process(&input, SR, 4), band_filter(&input, 1000.0, 4000.0, SR, 4));
    let quiet = sine(250.0, 0.4);
    let out = t.process(&quiet, SR, 4).unwrap_or_default();
    assert!(tail_rms(&out) / tail_rms(&quiet) < 0.02);
}

#[test]
fn enabled_toggle_with_a_bad_band_is_an_error() {
    let mut t = BandOnly::new(3000.0, 1000.0);
    t.enabled = true;
    assert_eq!(t.process(&[0.1, 0.2], SR, 4), Err(BandError::LowNotBelowHigh));
}

#[test]
fn set_band_stores_a_valid_band() {
    let mut t = BandOnly::new(1000.0, 4000.0);
    assert_eq!(t.set_band(200.0, 800.0, SR), Ok(()));
    assert_eq!(t.low_hz, 200.0);
    assert_eq!(t.high_hz, 800.0);
    assert!(!t.enabled);
}

#[test]
fn set_band_with_an_invalid_band_changes_nothing() {
    let mut t = BandOnly::new(1000.0, 4000.0);
    t.enabled = true;
    assert_eq!(t.set_band(900.0, 100.0, SR), Err(BandError::LowNotBelowHigh));
    assert_eq!(t.set_band(100.0, 30000.0, SR), Err(BandError::OutOfRange));
    assert_eq!(t, BandOnly { enabled: true, low_hz: 1000.0, high_hz: 4000.0 });
}
