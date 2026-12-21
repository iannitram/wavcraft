//! Tests for session time signature properties.

use super::{message, new_session, with_clip};

#[test]
fn the_default_time_signature_is_4_4() {
    assert_eq!(new_session().time_signature(), (4, 4));
}

#[test]
fn set_time_signature_returns_the_old_one() {
    let mut m = new_session();
    assert_eq!(m.set_time_signature(3, 4), Ok((4, 4)));
    assert_eq!(m.time_signature(), (3, 4));
    assert_eq!(m.set_time_signature(6, 8), Ok((3, 4)));
    assert_eq!(m.time_signature(), (6, 8));
}

#[test]
fn the_beat_count_is_1_to_64() {
    let mut m = new_session();
    assert!(m.set_time_signature(0, 4).is_err());
    assert_eq!(m.time_signature(), (4, 4));
    assert!(m.set_time_signature(1, 4).is_ok());
    assert_eq!(m.time_signature(), (1, 4));
    assert!(m.set_time_signature(64, 4).is_ok());
    assert_eq!(m.time_signature(), (64, 4));
    assert!(m.set_time_signature(65, 4).is_err());
    assert_eq!(m.time_signature(), (64, 4));
}

#[test]
fn the_note_value_is_a_power_of_two_up_to_64() {
    let mut m = new_session();
    for d in [1, 2, 4, 8, 16, 32, 64] {
        assert!(m.set_time_signature(3, d).is_ok(), "{d}");
        assert_eq!(m.time_signature(), (3, d));
    }
    for d in [0, 3, 5, 6, 7, 9, 12, 128] {
        assert!(m.set_time_signature(3, d).is_err(), "{d}");
        assert_eq!(m.time_signature(), (3, 64));
    }
}

#[test]
fn a_bad_time_signature_is_refused_with_the_rule_and_changes_nothing() {
    let mut m = new_session();
    let text = message(m.set_time_signature(65, 4));
    assert_eq!(text, "a time signature needs 1 to 64 beats over a note value of 1, 2, 4, 8, 16, 32 or 64, not 65/4");
    let text = message(m.set_time_signature(4, 3));
    assert!(text.ends_with("not 4/3"), "{text}");
    assert_eq!(m.time_signature(), (4, 4));
}

#[test]
fn set_time_signature_keeps_later_meter_changes() {
    let mut m = new_session();
    m.session.tempo.set_meter(3840, 7, 8).unwrap();
    assert_eq!(m.set_time_signature(3, 4), Ok((4, 4)));
    assert_eq!(m.time_signature(), (3, 4));
    let meters = m.session.tempo.meters();
    assert_eq!(meters.len(), 2);
    assert_eq!((meters[1].numerator, meters[1].denominator), (7, 8));
}

#[test]
fn time_signature_may_change_while_the_session_holds_audio() {
    let (mut m, _) = with_clip();
    assert_eq!(m.set_time_signature(5, 4), Ok((4, 4)));
    assert_eq!(m.time_signature(), (5, 4));
}
