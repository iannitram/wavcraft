use soundcraft_model::{BitDepthSetting, MAX_NAME_CHARS, TrackId};

use super::super::Multitrack;
use super::split_name;

#[test]
fn split_name_appends_side_suffix() {
    assert_eq!(split_name("Drums", 'L'), "Drums L");
    assert_eq!(split_name("Drums", 'R'), "Drums R");
}

#[test]
fn split_name_truncates_to_max_name_chars() {
    let long = "A".repeat(MAX_NAME_CHARS + 10);
    let out = split_name(&long, 'L');
    assert_eq!(out.chars().count(), MAX_NAME_CHARS);
    assert!(out.ends_with(" L"));
}

#[test]
fn split_name_truncates_on_char_boundaries() {
    let unicode = "\u{00e9}".repeat(MAX_NAME_CHARS + 5);
    let out = split_name(&unicode, 'R');
    assert_eq!(out.chars().count(), MAX_NAME_CHARS);
    assert!(out.ends_with(" R"));
}

#[test]
fn split_to_mono_rejects_unknown_track() {
    let mut mt = Multitrack::new("Test", 48_000, BitDepthSetting::Float32).expect("create session");
    let err = mt.split_to_mono(TrackId(99_999));
    assert!(err.is_err());
}
