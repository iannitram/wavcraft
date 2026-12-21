//! Step selection tests (`nice_step`) and stated ruler constants for decimal and clock formats.

use wavcraft_core::ruler::{
    MAX_SECONDS, MAX_TICKS, RulerError,
    RulerFormat::{Decimal, MinSec},
    nice_step,
};

use super::good;

#[test]
fn the_limits_are_the_stated_ones() {
    assert_eq!(MAX_TICKS, 2000);
    assert_eq!(MAX_SECONDS, 1.0e9);
}

#[test]
fn nice_step_decimal_is_one_two_or_five_times_a_power_of_ten() {
    let cases = [
        (0.0004, 0.001),
        (0.001, 0.001),
        (0.0011, 0.002),
        (0.003, 0.005),
        (0.05, 0.05),
        (0.06, 0.1),
        (0.2, 0.2),
        (0.21, 0.5),
        (1.0, 1.0),
        (1.0001, 2.0),
        (4.9, 5.0),
        (5.0, 5.0),
        (5.1, 10.0),
        (999.0, 1000.0),
        (4_000_000.0, 5_000_000.0),
    ];
    for (i, (min, want)) in cases.into_iter().enumerate() {
        assert_eq!(good(nice_step(min, Decimal)), want, "case {i}: minimum {min}");
    }
}

#[test]
fn nice_step_decimal_tops_out_at_five_million_seconds() {
    assert_eq!(good(nice_step(5_000_000.0, Decimal)), 5_000_000.0);
    assert_eq!(nice_step(5_000_001.0, Decimal), Err(RulerError::StepOutOfRange));
    assert_eq!(nice_step(4_999_999.0, Decimal), Ok(5_000_000.0));
}

#[test]
fn nice_step_minsec_uses_the_clock_friendly_table() {
    let cases = [
        (0.0004, 0.001),
        (0.05, 0.05),
        (0.06, 0.1),
        (0.5, 0.5),
        (0.7, 1.0),
        (1.0, 1.0),
        (1.5, 2.0),
        (3.0, 5.0),
        (5.5, 10.0),
        (10.0, 10.0),
        (11.0, 15.0),
        (15.0, 15.0),
        (16.0, 30.0),
        (31.0, 60.0),
        (61.0, 120.0),
        (121.0, 300.0),
        (301.0, 600.0),
        (601.0, 900.0),
        (901.0, 1800.0),
        (1801.0, 3600.0),
        (3600.0, 3600.0),
    ];
    for (i, (min, want)) in cases.into_iter().enumerate() {
        assert_eq!(good(nice_step(min, MinSec)), want, "case {i}: minimum {min}");
    }
}

#[test]
fn nice_step_minsec_tops_out_at_one_hour() {
    assert_eq!(nice_step(3600.5, MinSec), Err(RulerError::StepOutOfRange));
    assert_eq!(nice_step(3599.5, MinSec), Ok(3600.0));
    assert_eq!(nice_step(3601.0, MinSec), Err(RulerError::StepOutOfRange));
}

#[test]
fn nice_step_refuses_a_minimum_it_cannot_use() {
    for format in [Decimal, MinSec] {
        assert_eq!(nice_step(f64::NAN, format), Err(RulerError::NotFinite));
        assert_eq!(nice_step(f64::INFINITY, format), Err(RulerError::NotFinite));
        assert_eq!(nice_step(f64::NEG_INFINITY, format), Err(RulerError::NotFinite));
        assert_eq!(nice_step(0.0, format), Err(RulerError::NonPositiveStep));
        assert_eq!(nice_step(-1.0, format), Err(RulerError::NonPositiveStep));
    }
}
