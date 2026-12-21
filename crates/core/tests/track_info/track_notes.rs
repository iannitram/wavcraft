//! Tests for reading and setting track notes on `Multitrack`.

use wavcraft_core::multitrack::soundcraft_model::Session;

use super::{gone_id, msg, two_tracks};

#[test]
fn a_new_track_has_no_notes() {
    let (m, a, b) = two_tracks();
    assert_eq!(m.track_notes(a), Ok(""));
    assert_eq!(m.track_notes(b), Ok(""));
}

#[test]
fn set_track_notes_sets_one_track_and_returns_the_old_notes() {
    let (mut m, a, b) = two_tracks();
    assert_eq!(m.set_track_notes(a, "  DI, no amp  "), Ok(String::new()));
    assert_eq!(m.track_notes(a), Ok("DI, no amp"));
    assert_eq!(m.track_notes(b), Ok(""));
    assert_eq!(m.session.track(a).expect("track a").comments, "DI, no amp");
    assert_eq!(m.set_track_notes(a, "second\nline"), Ok(String::from("DI, no amp")));
    assert_eq!(m.track_notes(a), Ok("second\nline"));
}

#[test]
fn blank_text_clears_the_track_notes() {
    let (mut m, a, _) = two_tracks();
    m.set_track_notes(a, "keep me").expect("set");
    assert_eq!(m.set_track_notes(a, " \n\t "), Ok(String::from("keep me")));
    assert_eq!(m.track_notes(a), Ok(""));
    m.set_track_notes(a, "again").expect("set again");
    assert_eq!(m.set_track_notes(a, ""), Ok(String::from("again")));
    assert_eq!(m.track_notes(a), Ok(""));
}

#[test]
fn refused_track_notes_change_nothing() {
    let (mut m, a, _) = two_tracks();
    m.set_track_notes(a, "original").expect("set");
    assert!(msg(m.set_track_notes(a, "bad\u{0}text")).contains("control characters"));
    assert_eq!(m.track_notes(a), Ok("original"));
    let over = "x".repeat(4097);
    assert!(msg(m.set_track_notes(a, &over)).contains("4096"));
    assert_eq!(m.track_notes(a), Ok("original"));
    let on = "y".repeat(4096);
    assert_eq!(m.set_track_notes(a, &on), Ok(String::from("original")));
    assert_eq!(m.track_notes(a).map(str::len), Ok(4096));
}

#[test]
fn track_notes_are_per_track() {
    let (mut m, a, b) = two_tracks();
    m.set_track_notes(a, "for a").expect("a");
    m.set_track_notes(b, "for b").expect("b");
    assert_eq!(m.track_notes(a), Ok("for a"));
    assert_eq!(m.track_notes(b), Ok("for b"));
    m.set_track_notes(a, "").expect("clear a");
    assert_eq!(m.track_notes(b), Ok("for b"));
}

#[test]
fn an_unknown_track_is_refused_for_notes() {
    let (mut m, a, _) = two_tracks();
    m.set_track_notes(a, "mine").expect("set");
    let gone = gone_id(&mut m);
    assert_eq!(msg(m.track_notes(gone)), "no such track");
    assert_eq!(msg(m.set_track_notes(gone, "x")), "no such track");
    assert_eq!(msg(m.set_track_notes(gone, "")), "no such track");
    assert_eq!(m.track_notes(a), Ok("mine"));
}

#[test]
fn set_track_notes_leaves_the_rest_of_the_track_alone() {
    let (mut m, a, _) = two_tracks();
    m.set_track_color(a, [4, 5, 6]).expect("colour");
    let before = m.session.track(a).expect("track a").clone();
    m.set_track_notes(a, "hello").expect("notes");
    let mut after = m.session.track(a).expect("track a").clone();
    assert_eq!(after.comments, "hello");
    after.comments = before.comments.clone();
    assert_eq!(after, before);
}

#[test]
fn track_notes_survive_the_models_json_round_trip_with_unicode() {
    let (mut m, a, b) = two_tracks();
    let text = "Caf\u{e9} \u{65e5}\u{672c}\u{8a9e} \u{1f3b5}\nline two\tTabbed";
    m.set_track_notes(a, text).expect("notes");
    let json = m.to_json().expect("to json");
    let back = Session::from_json(&json).expect("from json");
    assert_eq!(back.track(a).expect("track a").comments, text);
    assert_eq!(back.track(b).expect("track b").comments, "");
}

#[test]
fn a_full_length_note_survives_the_round_trip_uncut() {
    let (mut m, a, _) = two_tracks();
    let text = "\u{65e5}".repeat(4096);
    m.set_track_notes(a, &text).expect("notes");
    let back = Session::from_json(&m.to_json().expect("to json")).expect("from json");
    assert_eq!(back.track(a).expect("track a").comments.chars().count(), 4096);
}
