//! Serialization and `Settings` coexistence tests for `VideoPrefs`.

use wavcraft_core::settings::Settings;
use wavcraft_core::settings::video::{COMMENT, KEYS, VideoPrefs};

use super::{custom, custom_block, default_block};

#[test]
fn to_text_writes_the_comment_and_four_lines() {
    assert_eq!(VideoPrefs::default().to_text(), default_block());
    assert_eq!(custom().to_text(), custom_block());
    assert!(COMMENT.starts_with("# video_*"));
}

#[test]
fn serialize_into_nothing_is_just_the_block() {
    assert_eq!(VideoPrefs::default().serialize(""), default_block());
    assert_eq!(custom().serialize(""), custom_block());
}

#[test]
fn serialize_keeps_every_other_line_unchanged_and_in_order() {
    let existing = "# WavCraft settings.\nsession_folder = /home/user/sessions\n\ncrossfade_cut_join_ms = 7\n  output_device = Speakers (USB)  \nmystery = 1\nnot a setting\n";
    let out = custom().serialize(existing);
    assert_eq!(out, format!("{existing}{}", custom_block()));
}

#[test]
fn serialize_replaces_its_own_lines_and_old_comment_wherever_they_are() {
    let existing = format!(
        "# WavCraft settings.\nsession_folder = /home/user/sessions\nvideo_overlay_size = 9\n{COMMENT}\ncrossfade_edge_ms = 7\n   video_overlay_corner   =   top-left  \nvideo_spot_frame_on_scrub = true\nvideo_overlay_timecode = nonsense\nmystery = 1\n"
    );
    let out = custom().serialize(&existing);
    let expected = format!("# WavCraft settings.\nsession_folder = /home/user/sessions\ncrossfade_edge_ms = 7\nmystery = 1\n{}", custom_block());
    assert_eq!(out, expected);
    assert_eq!(out.matches("video_overlay_size").count(), 1);
}

#[test]
fn serialize_removes_every_repeat_of_its_keys() {
    let out = custom().serialize("video_overlay_size = 3\nvideo_overlay_size = 4\nvideo_overlay_size = 5\n");
    assert_eq!(out, custom_block());
}

#[test]
fn serialize_keeps_commented_out_and_look_alike_lines() {
    let existing = "# video_overlay_size = 9\nvideo_overlay_size_extra = 1\nmy_video_overlay_size = 2\nvideo_overlay = 3\n";
    let out = custom().serialize(existing);
    assert_eq!(out, format!("{existing}{}", custom_block()));
}

#[test]
fn serialize_adds_a_newline_when_the_last_line_has_none() {
    let out = custom().serialize("session_folder = /home/user/sessions");
    assert_eq!(out, format!("session_folder = /home/user/sessions\n{}", custom_block()));
}

#[test]
fn serialize_keeps_windows_line_ends_of_the_other_lines() {
    let out = custom().serialize("a = 1\r\nvideo_overlay_size = 9\r\nb = 2\r\n");
    assert_eq!(out, format!("a = 1\r\nb = 2\r\n{}", custom_block()));
}

#[test]
fn serialize_twice_gives_the_same_text() {
    let existing = "session_folder = /home/user/sessions\nvideo_overlay_size = 9\nmystery = 1\n";
    let once = custom().serialize(existing);
    let twice = custom().serialize(&once);
    assert_eq!(once, twice);
    // A different second set of values replaces the first, not adds to it.
    let other = VideoPrefs::default().serialize(&once);
    assert_eq!(other, format!("session_folder = /home/user/sessions\nmystery = 1\n{}", default_block()));
}

#[test]
fn serialize_then_load_from_gives_the_same_preferences() {
    for p in [VideoPrefs::default(), custom()] {
        assert_eq!(VideoPrefs::load_from(&p.serialize("")), p);
        assert_eq!(VideoPrefs::load_from(&p.serialize("mystery = 1\nvideo_overlay_size = 3\n")), p);
    }
}

#[test]
fn the_settings_file_keeps_its_own_lines_and_ignores_ours() {
    let settings_text = Settings::default().to_text();
    let out = custom().serialize(&settings_text);
    assert!(out.starts_with(&settings_text));
    assert_eq!(Settings::parse(&out), Settings::default());
    assert_eq!(VideoPrefs::load_from(&out), custom());
    // The Settings keys and ours never overlap.
    for key in KEYS {
        assert!(!wavcraft_core::settings::KEYS.contains(&key), "{key}");
    }
}

#[test]
fn settings_text_with_our_keys_still_loads_as_settings() {
    let mut s = Settings::default();
    s.set("crossfade_edge_ms", "9").unwrap();
    let out = custom().serialize(&s.to_text());
    assert_eq!(Settings::parse(&out), s);
}
