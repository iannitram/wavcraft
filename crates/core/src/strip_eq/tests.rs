//! Unit tests for mixer strip quick EQ.

use super::*;
use crate::effects::validate;

/// Returns a sample non-flat strip EQ configuration for tests.
fn knobs() -> StripEq {
    StripEq { low_db: 3.0, mid_db: -4.5, mid_hz: 1200.0, mid_q: 2.5, high_db: 6.0 }
}

#[test]
fn default_is_flat_and_passes_validation() {
    let strip = StripEq::default();
    assert!(strip.is_flat());
    assert_eq!(validate(&ParametricEq, &strip.to_params()), Ok(()));
}

#[test]
fn to_params_passes_the_effect_validation() {
    let p = knobs().to_params();
    assert_eq!(validate(&ParametricEq, &p), Ok(()));
    assert_eq!(
        (p[peq::LOW_FREQ], p[peq::LOW_GAIN], p[peq::B1_FREQ], p[peq::B1_GAIN], p[peq::B1_Q], p[peq::HIGH_FREQ], p[peq::HIGH_GAIN]),
        (100.0, 3.0, 1200.0, -4.5, 2.5, 8000.0, 6.0)
    );
}

#[test]
fn params_round_trip_through_from_params() {
    assert_eq!(StripEq::from_params(&knobs().to_params()), Some(knobs()));
    assert_eq!(StripEq::from_params(&StripEq::default().to_params()), Some(StripEq::default()));
}

#[test]
fn values_are_clamped_to_the_effect_ranges() {
    let wild = StripEq { low_db: 99.0, mid_db: -99.0, mid_hz: 5.0, mid_q: 100.0, high_db: f64::NAN };
    let wp = wild.to_params();
    assert_eq!((wp[peq::LOW_GAIN], wp[peq::B1_FREQ], wp[peq::B1_GAIN], wp[peq::B1_Q], wp[peq::HIGH_GAIN]), (24.0, 20.0, -24.0, 20.0, 0.0));
    let other = StripEq { low_db: -99.0, mid_db: 99.0, mid_hz: 99999.0, mid_q: 0.01, high_db: 30.0 };
    let op = other.to_params();
    assert_eq!((op[peq::LOW_GAIN], op[peq::B1_FREQ], op[peq::B1_GAIN], op[peq::B1_Q], op[peq::HIGH_GAIN]), (-24.0, 20000.0, 24.0, 0.1, 24.0));
    assert_eq!(validate(&ParametricEq, &wp), Ok(()));
    assert_eq!(wild.clamped().mid_q, 20.0);
}

#[test]
fn from_params_of_the_wrong_length_is_none() {
    let params = knobs().to_params();
    assert_eq!(StripEq::from_params(&params[..9]), None);
    let mut longer = params.clone();
    longer.push(0.0);
    assert_eq!(StripEq::from_params(&longer), None);
    assert_eq!(StripEq::from_params(&[]), None);
}

#[test]
fn from_params_refuses_settings_the_strip_cannot_write() {
    let mut bell2 = knobs().to_params();
    bell2[peq::B2_GAIN] = 3.0;
    assert_eq!(StripEq::from_params(&bell2), None);
    let mut shelf = knobs().to_params();
    shelf[peq::LOW_FREQ] = 200.0;
    assert_eq!(StripEq::from_params(&shelf), None);
    let mut out_of_range = knobs().to_params();
    out_of_range[peq::LOW_GAIN] = 40.0;
    assert_eq!(StripEq::from_params(&out_of_range), None);
}

#[test]
fn is_flat_looks_at_the_three_gains_only() {
    let flat_moved = StripEq { mid_hz: 3000.0, mid_q: 5.0, ..StripEq::default() };
    assert!(flat_moved.is_flat());
    assert!(!StripEq { low_db: 1.0, ..StripEq::default() }.is_flat());
    assert!(!StripEq { mid_db: -1.0, ..StripEq::default() }.is_flat());
    assert!(!StripEq { high_db: 0.5, ..StripEq::default() }.is_flat());
}
