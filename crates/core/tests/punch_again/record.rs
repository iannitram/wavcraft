//! Construction and range recording tests for `PunchAgain`.

use super::*;

#[test]
fn new_memory_has_no_last() {
    assert_eq!(PunchAgain::new().last(), None);
}

#[test]
fn default_memory_is_empty() {
    assert_eq!(PunchAgain::default().last(), None);
}

#[test]
fn record_stores_the_range() {
    let m = remembered(48_000, 96_000);
    assert_eq!(m.last(), Some(Range::new(48_000, 96_000)));
}

#[test]
fn record_replaces_the_previous_range() {
    let mut m = remembered(100, 200);
    m.record(300, 450).unwrap();
    assert_eq!(m.last(), Some(Range::new(300, 450)));
}

#[test]
fn record_accepts_a_range_from_zero() {
    assert_eq!(remembered(0, 10).last(), Some(Range::new(0, 10)));
}

#[test]
fn record_accepts_a_one_frame_range() {
    assert_eq!(remembered(5, 6).last(), Some(Range::new(5, 6)));
}

#[test]
fn record_refuses_a_negative_start() {
    let mut m = PunchAgain::new();
    let e = m.record(-1, 10).unwrap_err();
    assert!(e.0.contains("0 <= in < out"), "{}", e.0);
    assert_eq!(m.last(), None);
}

#[test]
fn record_refuses_an_empty_range() {
    let mut m = PunchAgain::new();
    let e = m.record(10, 10).unwrap_err();
    assert!(e.0.contains("0 <= in < out"), "{}", e.0);
    assert_eq!(m.last(), None);
}

#[test]
fn record_refuses_a_reversed_range() {
    let mut m = PunchAgain::new();
    assert!(m.record(20, 10).is_err());
    assert_eq!(m.last(), None);
}

#[test]
fn a_refused_record_keeps_the_previous_range() {
    let mut m = remembered(100, 200);
    assert!(m.record(50, 40).is_err());
    assert!(m.record(-5, 40).is_err());
    assert!(m.record(60, 60).is_err());
    assert_eq!(m.last(), Some(Range::new(100, 200)));
}
