//! Input validation and [`RulerError`] display message tests.

use wavcraft_core::ruler::{
    RulerError,
    RulerFormat::{Decimal, MinSec},
    ruler_ticks, validate_ruler_input,
};

#[test]
fn validate_accepts_a_usable_range() {
    assert_eq!(validate_ruler_input(0.0, 10.0, 800.0, 80.0), Ok(()));
    assert_eq!(validate_ruler_input(0.0, 1.0e9, 0.5, 0.25), Ok(()));
    assert_eq!(validate_ruler_input(-0.0, 1.0, 1.0, 1.0), Ok(()));
}

#[test]
fn validate_refuses_numbers_that_are_not_finite() {
    let nan = f64::NAN;
    let inf = f64::INFINITY;
    let cases = [
        (nan, 10.0, 800.0, 80.0),
        (0.0, nan, 800.0, 80.0),
        (0.0, 10.0, nan, 80.0),
        (0.0, 10.0, 800.0, nan),
        (f64::NEG_INFINITY, 10.0, 800.0, 80.0),
        (0.0, inf, 800.0, 80.0),
        (0.0, 10.0, inf, 80.0),
        (0.0, 10.0, 800.0, inf),
    ];
    for (i, (start, end, width, spacing)) in cases.into_iter().enumerate() {
        assert_eq!(validate_ruler_input(start, end, width, spacing), Err(RulerError::NotFinite), "case {i}");
    }
}

#[test]
fn validate_refuses_a_negative_start() {
    assert_eq!(validate_ruler_input(-0.001, 10.0, 800.0, 80.0), Err(RulerError::NegativeTime));
}

#[test]
fn validate_refuses_an_empty_or_reversed_range() {
    assert_eq!(validate_ruler_input(5.0, 5.0, 800.0, 80.0), Err(RulerError::EmptyRange));
    assert_eq!(validate_ruler_input(5.0, 4.0, 800.0, 80.0), Err(RulerError::EmptyRange));
    assert_eq!(validate_ruler_input(5.0, 5.001, 800.0, 80.0), Ok(()));
}

#[test]
fn validate_refuses_times_past_the_limit() {
    assert_eq!(validate_ruler_input(0.0, 999_999_999.0, 800.0, 80.0), Ok(()));
    assert_eq!(validate_ruler_input(0.0, 1.0e9, 800.0, 80.0), Ok(()));
    assert_eq!(validate_ruler_input(0.0, 1_000_000_001.0, 800.0, 80.0), Err(RulerError::TimeTooLarge));
}

#[test]
fn validate_refuses_a_width_or_spacing_of_zero_or_less() {
    assert_eq!(validate_ruler_input(0.0, 10.0, 0.0, 80.0), Err(RulerError::ZeroWidth));
    assert_eq!(validate_ruler_input(0.0, 10.0, -1.0, 80.0), Err(RulerError::ZeroWidth));
    assert_eq!(validate_ruler_input(0.0, 10.0, 800.0, 0.0), Err(RulerError::ZeroSpacing));
    assert_eq!(validate_ruler_input(0.0, 10.0, 800.0, -1.0), Err(RulerError::ZeroSpacing));
}

#[test]
fn every_error_says_what_is_wrong() {
    let cases = [
        (RulerError::NotFinite, "ruler input is not a finite number"),
        (RulerError::NegativeTime, "ruler time is negative"),
        (RulerError::EmptyRange, "ruler range is empty or reversed: the end must be after the start"),
        (RulerError::ZeroWidth, "ruler width must be more than 0 pixels"),
        (RulerError::ZeroSpacing, "ruler label spacing must be more than 0 pixels"),
        (RulerError::TimeTooLarge, "ruler time is beyond 1000000000 seconds"),
        (RulerError::NonPositiveStep, "ruler step must be more than 0 seconds"),
        (RulerError::StepOutOfRange, "no ruler step is wide enough for that label spacing"),
        (RulerError::TooManyTicks, "that range needs more than 2000 ruler ticks"),
    ];
    for (i, (error, want)) in cases.into_iter().enumerate() {
        assert_eq!(error.to_string(), want, "case {i}");
    }
}

#[test]
fn ruler_ticks_checks_its_own_input() {
    let cases = [
        (f64::NAN, 10.0, 800.0, 80.0, RulerError::NotFinite),
        (0.0, f64::INFINITY, 800.0, 80.0, RulerError::NotFinite),
        (-1.0, 10.0, 800.0, 80.0, RulerError::NegativeTime),
        (5.0, 5.0, 800.0, 80.0, RulerError::EmptyRange),
        (6.0, 5.0, 800.0, 80.0, RulerError::EmptyRange),
        (0.0, 10.0, 0.0, 80.0, RulerError::ZeroWidth),
        (0.0, 10.0, 800.0, 0.0, RulerError::ZeroSpacing),
        (0.0, 1_000_000_001.0, 800.0, 80.0, RulerError::TimeTooLarge),
    ];
    for (i, (start, end, width, spacing, want)) in cases.into_iter().enumerate() {
        for format in [Decimal, MinSec] {
            assert_eq!(ruler_ticks(start, end, width, spacing, format), Err(want), "case {i}");
        }
    }
}
