//! Tests for `clean_track_notes` and `TRACK_NOTES_MAX_CHARS`.

use wavcraft_core::multitrack::soundcraft_model::MAX_COMMENT_CHARS;
use wavcraft_core::multitrack::track_info::{TRACK_NOTES_MAX_CHARS, clean_track_notes};

use super::msg;

#[test]
fn the_notes_limit_is_the_models() {
    assert_eq!(TRACK_NOTES_MAX_CHARS, 4096);
    assert_eq!(TRACK_NOTES_MAX_CHARS, MAX_COMMENT_CHARS);
}

#[test]
fn clean_track_notes_trims_and_keeps_inner_text() {
    assert_eq!(clean_track_notes("  take 3, keep  "), Ok(String::from("take 3, keep")));
    assert_eq!(clean_track_notes("line one\nline two\n\tindented"), Ok(String::from("line one\nline two\n\tindented")));
    assert_eq!(clean_track_notes("\n\n  a b  \n"), Ok(String::from("a b")));
}

#[test]
fn clean_track_notes_blank_text_is_empty() {
    assert_eq!(clean_track_notes(""), Ok(String::new()));
    assert_eq!(clean_track_notes("   "), Ok(String::new()));
    assert_eq!(clean_track_notes(" \n\t \n "), Ok(String::new()));
}

#[test]
fn clean_track_notes_keeps_unicode_as_typed() {
    let text = "Caf\u{e9} \u{65e5}\u{672c}\u{8a9e} \u{1f3b5} na\u{ef}ve";
    assert_eq!(clean_track_notes(text), Ok(text.to_string()));
}

#[test]
fn clean_track_notes_refuses_control_characters_but_not_newline_or_tab() {
    for c in ['\u{0}', '\u{7}', '\u{8}', '\r', '\u{1b}', '\u{7f}', '\u{85}'] {
        let text = format!("a{c}b");
        assert!(msg(clean_track_notes(&text)).contains("control characters"), "U+{:04X}", c as u32);
    }
    assert_eq!(clean_track_notes("a\nb\tc"), Ok(String::from("a\nb\tc")));
    assert!(msg(clean_track_notes("a\r\nb")).contains("U+000D"));
}

#[test]
fn clean_track_notes_accepts_exactly_the_limit_and_refuses_one_more() {
    let at = "a".repeat(4095);
    let on = "a".repeat(4096);
    let over = "a".repeat(4097);
    assert_eq!(clean_track_notes(&at), Ok(at.clone()));
    assert_eq!(clean_track_notes(&on), Ok(on.clone()));
    let m = msg(clean_track_notes(&over));
    assert!(m.contains("at most 4096 characters"), "{m}");
    assert!(m.contains("has 4097"), "{m}");
}

#[test]
fn clean_track_notes_counts_characters_not_bytes() {
    let wide = "\u{65e5}".repeat(4096);
    assert_eq!(wide.len(), 12_288);
    assert_eq!(clean_track_notes(&wide), Ok(wide.clone()));
    assert!(clean_track_notes(&"\u{65e5}".repeat(4097)).is_err());
    let emoji = "\u{1f3b5}".repeat(4096);
    assert_eq!(clean_track_notes(&emoji), Ok(emoji.clone()));
    assert!(clean_track_notes(&"\u{1f3b5}".repeat(4097)).is_err());
}

#[test]
fn clean_track_notes_counts_after_trimming() {
    let padded = format!("  {}  \n", "a".repeat(4096));
    assert_eq!(clean_track_notes(&padded), Ok("a".repeat(4096)));
    let padded_over = format!("  {}  \n", "a".repeat(4097));
    assert!(clean_track_notes(&padded_over).is_err());
}
