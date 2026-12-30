//! Integration tests for session title validation and JSON round-tripping.

use wavcraft_core::multitrack::notes::{NOTES_MAX_CHARS, TITLE_MAX_CHARS, clean_title};
use wavcraft_core::multitrack::soundcraft_model::Session;

use super::{err_text, session};

#[test]
fn a_title_is_trimmed_and_is_the_sessions_name() {
    let mut m = session();
    m.set_title("  Mix v2  ").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.title(), "Mix v2");
    assert_eq!(m.name(), "Mix v2");
    assert_eq!(m.session.name, "Mix v2");
}

#[test]
fn an_empty_title_is_refused_and_changes_nothing() {
    let mut m = session();
    for blank in ["", "   ", " \t\n"] {
        let msg = err_text(m.set_title(blank));
        assert!(msg.contains("cannot be empty"), "{blank:?} gave: {msg}");
        assert_eq!(m.title(), "Demo");
    }
}

#[test]
fn a_title_is_one_line_with_no_control_characters() {
    let mut m = session();
    for bad in ["A\nB", "A\tB", "A\u{0}B", "A\rB", "A\u{7f}B"] {
        let msg = err_text(m.set_title(bad));
        assert!(msg.contains("control character"), "{bad:?} gave: {msg}");
        assert_eq!(m.title(), "Demo");
    }
}

#[test]
fn a_title_may_be_exactly_the_maximum_and_not_one_more() {
    let mut m = session();
    let full = "t".repeat(TITLE_MAX_CHARS);
    m.set_title(&full).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.title().chars().count(), 256);
    let msg = err_text(m.set_title(&"t".repeat(TITLE_MAX_CHARS + 1)));
    assert!(msg.contains("at most 256 characters"), "message was: {msg}");
    assert_eq!(m.title(), full);
    let wide = "日".repeat(TITLE_MAX_CHARS);
    m.set_title(&wide).unwrap_or_else(|e| panic!("characters, not bytes: {e}"));
    assert_eq!(m.title(), wide);
}

#[test]
fn unicode_titles_are_kept_and_clean_title_matches() {
    let mut m = session();
    m.set_title("Café 日本 🎹").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.title(), "Café 日本 🎹");
    assert_eq!(clean_title(" a "), Ok(String::from("a")));
    assert!(clean_title("").is_err());
    assert!(clean_title("a\nb").is_err());
}

#[test]
fn notes_and_title_do_not_touch_each_other_or_the_tracks() {
    let mut m = session();
    m.add_track(Some("Voice"), 1).unwrap_or_else(|e| panic!("{e}"));
    m.set_notes("n").unwrap_or_else(|e| panic!("{e}"));
    let tracks = m.session.tracks.clone();
    m.set_title("T").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((m.title(), m.notes()), ("T", "n"));
    m.set_notes("n2").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((m.title(), m.notes()), ("T", "n2"));
    assert_eq!(m.session.tracks, tracks);
    assert_eq!(m.track_count(), 1);
}

#[test]
fn title_and_notes_round_trip_through_the_session_json() {
    let mut m = session();
    m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    let notes = format!("Café 日本語 🎹\n\tsecond line\n{}", "é".repeat(NOTES_MAX_CHARS - 40));
    m.set_title("Mix 日本 🎹").unwrap_or_else(|e| panic!("{e}"));
    m.set_notes(&notes).unwrap_or_else(|e| panic!("{e}"));
    let text = m.to_json().unwrap_or_else(|e| panic!("{e}"));
    let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(value["comments"].as_str(), Some(m.notes()));
    assert_eq!(value["name"].as_str(), Some("Mix 日本 🎹"));
    let back = Session::from_json(&text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(back.comments, m.notes());
    assert_eq!(back.name, "Mix 日本 🎹");
    assert_eq!(back.tracks, m.session.tracks);
    let mut reopened = session();
    reopened.session = back;
    assert_eq!((reopened.title(), reopened.notes()), (m.title(), m.notes()));
}

#[test]
fn cleared_notes_round_trip_as_empty() {
    let mut m = session();
    m.set_notes("something").unwrap_or_else(|e| panic!("{e}"));
    m.set_notes("").unwrap_or_else(|e| panic!("{e}"));
    let back = Session::from_json(&m.to_json().unwrap_or_else(|e| panic!("{e}"))).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(back.comments, "");
}

#[test]
fn a_session_file_without_the_notes_field_still_loads() {
    let mut m = session();
    m.add_track(Some("Voice"), 1).unwrap_or_else(|e| panic!("{e}"));
    m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    m.set_notes("will be removed from the file").unwrap_or_else(|e| panic!("{e}"));
    let text = m.to_json().unwrap_or_else(|e| panic!("{e}"));
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    let removed = value.as_object_mut().and_then(|o| o.remove("comments"));
    assert!(removed.is_some(), "the file really had the field before it was removed");
    assert!(value.get("comments").is_none());
    let old_file = value.to_string();
    let back = Session::from_json(&old_file).unwrap_or_else(|e| panic!("an older file must load: {e}"));
    assert_eq!(back.comments, "");
    assert_eq!(back.name, "Demo");
    assert_eq!(back.tracks, m.session.tracks);
    let mut reopened = session();
    reopened.session = back;
    assert_eq!(reopened.notes(), "");
    assert_eq!(reopened.track_count(), 2);
    reopened.set_notes("added later").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(reopened.notes(), "added later");
}

#[test]
fn a_hand_edited_file_with_oversize_notes_is_cut_by_the_model_which_is_why_longer_notes_are_refused() {
    let m = session();
    let text = m.to_json().unwrap_or_else(|e| panic!("{e}"));
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    value["comments"] = serde_json::Value::String("z".repeat(NOTES_MAX_CHARS + 904));
    let back = Session::from_json(&value.to_string()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(back.comments.chars().count(), NOTES_MAX_CHARS);
}
