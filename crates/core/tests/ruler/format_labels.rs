//! Label formatting tests (`format_label`) across decimal and `min:sec` ruler modes.

use wavcraft_core::ruler::{
    RulerError,
    RulerFormat::{Decimal, MinSec},
    format_label,
};

use super::good;

#[test]
fn decimal_labels_for_whole_second_steps() {
    let cases = [(12.0, "12s"), (0.0, "0s"), (2.6, "3s"), (2.4, "2s"), (123_456.0, "123456s")];
    for (i, (seconds, want)) in cases.into_iter().enumerate() {
        assert_eq!(good(format_label(seconds, 1.0, Decimal)), want, "case {i}: {seconds}");
    }
    assert_eq!(good(format_label(123_456.0, 1000.0, Decimal)), "123456s");
}

#[test]
fn decimal_labels_show_as_many_digits_as_the_step_needs() {
    let cases = [
        (1.5, 0.5, "1.5s"),
        (0.7, 0.1, "0.7s"),
        (0.25, 0.05, "0.25s"),
        (0.05, 0.05, "0.05s"),
        (0.07, 0.01, "0.07s"),
        (3.002, 0.002, "3.002s"),
        (1.2346, 0.001, "1.235s"),
        (1.26, 0.1, "1.3s"),
        (0.0, 0.2, "0.0s"),
    ];
    for (i, (seconds, step, want)) in cases.into_iter().enumerate() {
        assert_eq!(good(format_label(seconds, step, Decimal)), want, "case {i}: {seconds} at {step}");
    }
}

#[test]
fn decimal_digit_count_changes_exactly_at_1_s_100_ms_and_10_ms() {
    assert_eq!(good(format_label(2.0, 1.0, Decimal)), "2s");
    assert_eq!(good(format_label(2.0, 0.999, Decimal)), "2.0s");
    assert_eq!(good(format_label(1.0, 0.1, Decimal)), "1.0s");
    assert_eq!(good(format_label(1.0, 0.099, Decimal)), "1.00s");
    assert_eq!(good(format_label(1.0, 0.01, Decimal)), "1.00s");
    assert_eq!(good(format_label(1.0, 0.009, Decimal)), "1.000s");
    // The step is rounded to the nearest millisecond, not cut off or rounded up.
    assert_eq!(good(format_label(1.0, 0.0999996, Decimal)), "1.0s");
    assert_eq!(good(format_label(1.0, 0.0991, Decimal)), "1.00s");
}

#[test]
fn minsec_labels_for_steps_of_a_second_or_more() {
    let cases = [
        (0.0, 1.0, "0:00"),
        (5.0, 5.0, "0:05"),
        (65.0, 5.0, "1:05"),
        (90.0, 30.0, "1:30"),
        (59.6, 1.0, "1:00"),
        (3599.0, 1.0, "59:59"),
        (3600.0, 60.0, "1:00:00"),
        (3661.0, 1.0, "1:01:01"),
        (7325.0, 5.0, "2:02:05"),
        (36_000.0, 3600.0, "10:00:00"),
    ];
    for (i, (seconds, step, want)) in cases.into_iter().enumerate() {
        assert_eq!(good(format_label(seconds, step, MinSec)), want, "case {i}: {seconds} at {step}");
    }
}

#[test]
fn minsec_labels_show_milliseconds_only_below_a_one_second_step() {
    let cases = [
        (0.0, 0.001, "0:00.000"),
        (0.5, 0.5, "0:00.500"),
        (61.25, 0.25, "1:01.250"),
        (3600.002, 0.002, "1:00:00.002"),
        (1.2346, 0.001, "0:01.235"),
        (59.9996, 0.001, "1:00.000"),
    ];
    for (i, (seconds, step, want)) in cases.into_iter().enumerate() {
        assert_eq!(good(format_label(seconds, step, MinSec)), want, "case {i}: {seconds} at {step}");
    }
    assert_eq!(good(format_label(2.0, 1.0, MinSec)), "0:02");
    assert_eq!(good(format_label(2.0, 0.999, MinSec)), "0:02.000");
}

#[test]
fn format_label_refuses_what_it_cannot_write() {
    assert_eq!(format_label(f64::NAN, 1.0, Decimal), Err(RulerError::NotFinite));
    assert_eq!(format_label(f64::INFINITY, 1.0, MinSec), Err(RulerError::NotFinite));
    assert_eq!(format_label(1.0, f64::NAN, Decimal), Err(RulerError::NotFinite));
    assert_eq!(format_label(1.0, f64::INFINITY, MinSec), Err(RulerError::NotFinite));
    assert_eq!(format_label(-0.001, 1.0, Decimal), Err(RulerError::NegativeTime));
    assert_eq!(format_label(1.0, 0.0, Decimal), Err(RulerError::NonPositiveStep));
    assert_eq!(format_label(1.0, -1.0, MinSec), Err(RulerError::NonPositiveStep));
    assert_eq!(format_label(999_999_999.0, 1.0, Decimal), Ok("999999999s".to_string()));
    assert_eq!(format_label(1.0e9, 1.0, Decimal), Ok("1000000000s".to_string()));
    assert_eq!(format_label(1_000_000_001.0, 1.0, Decimal), Err(RulerError::TimeTooLarge));
}
