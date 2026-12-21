//! Tests for session name and tempo properties.

use super::{message, new_session, with_clip};

#[test]
fn rename_returns_the_old_name() {
    let mut m = new_session();
    assert_eq!(m.set_name("Take 2"), Ok("Mix".to_string()));
    assert_eq!(m.name(), "Take 2");
    assert_eq!(m.set_name("Take 3"), Ok("Take 2".to_string()));
    assert_eq!(m.name(), "Take 3");
}

#[test]
fn rename_trims_the_name() {
    let mut m = new_session();
    assert_eq!(m.set_name("  Final  "), Ok("Mix".to_string()));
    assert_eq!(m.name(), "Final");
}

#[test]
fn an_empty_name_is_refused_and_changes_nothing() {
    let mut m = new_session();
    assert_eq!(message(m.set_name("")), "a name cannot be empty");
    assert_eq!(message(m.set_name("   ")), "a name cannot be empty");
    assert_eq!(m.name(), "Mix");
}

#[test]
fn a_long_name_is_cut_to_256_characters() {
    let mut m = new_session();
    assert_eq!(m.set_name(&"x".repeat(300)), Ok("Mix".to_string()));
    assert_eq!(m.name().chars().count(), 256);
    let mut m = new_session();
    m.set_name(&"y".repeat(256)).unwrap();
    assert_eq!(m.name().chars().count(), 256);
}

#[test]
fn rename_is_allowed_while_the_session_holds_audio() {
    let (mut m, _) = with_clip();
    assert_eq!(m.set_name("Later"), Ok("Mix".to_string()));
    assert_eq!(m.name(), "Later");
}

#[test]
fn the_default_tempo_is_120() {
    assert_eq!(new_session().tempo_bpm(), 120.0);
}

#[test]
fn set_tempo_returns_the_old_tempo() {
    let mut m = new_session();
    assert_eq!(m.set_tempo_bpm(98.5), Ok(120.0));
    assert_eq!(m.tempo_bpm(), 98.5);
    assert_eq!(m.set_tempo_bpm(140.0), Ok(98.5));
    assert_eq!(m.tempo_bpm(), 140.0);
}

#[test]
fn tempo_bounds_are_5_and_1000() {
    let mut m = new_session();
    assert!(m.set_tempo_bpm(4.999).is_err());
    assert_eq!(m.tempo_bpm(), 120.0);
    assert!(m.set_tempo_bpm(5.0).is_ok());
    assert_eq!(m.tempo_bpm(), 5.0);
    assert!(m.set_tempo_bpm(1000.0).is_ok());
    assert_eq!(m.tempo_bpm(), 1000.0);
    assert!(m.set_tempo_bpm(1000.001).is_err());
    assert_eq!(m.tempo_bpm(), 1000.0);
}

#[test]
fn a_bad_tempo_is_refused_with_the_range_and_changes_nothing() {
    let mut m = new_session();
    for bpm in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -120.0] {
        let text = message(m.set_tempo_bpm(bpm));
        assert!(text.contains("5 to 1000 BPM"), "{text}");
        assert_eq!(m.tempo_bpm(), 120.0);
    }
    assert_eq!(message(m.set_tempo_bpm(2000.0)), "a tempo must be 5 to 1000 BPM, not 2000");
}

#[test]
fn set_tempo_changes_only_the_opening_tempo() {
    let mut m = new_session();
    m.session.tempo.set_tempo(960, 90.0).unwrap();
    assert_eq!(m.set_tempo_bpm(100.0), Ok(120.0));
    assert_eq!(m.session.tempo.tempo_at_tick(0), 100.0);
    assert_eq!(m.session.tempo.tempo_at_tick(960), 90.0);
    assert_eq!(m.session.tempo.tempos().len(), 2);
}

#[test]
fn tempo_may_change_while_the_session_holds_audio() {
    let (mut m, _) = with_clip();
    assert_eq!(m.set_tempo_bpm(90.0), Ok(120.0));
    assert_eq!(m.tempo_bpm(), 90.0);
}
