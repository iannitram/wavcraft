//! Tests for `MultitrackPrefs` text formatting, parsing, and merging with `Settings`.

use wavcraft_core::settings::Settings;
use wavcraft_core::settings::multitrack::{COMMENT, ClipColorMode, MultitrackPrefs};

use super::{CUSTOM_BLOCK, DEFAULT_BLOCK, custom};

#[test]
fn to_text_writes_the_comment_and_three_lines() {
    assert_eq!(MultitrackPrefs::default().to_text(), format!("{COMMENT}\n{DEFAULT_BLOCK}"));
    assert_eq!(custom().to_text(), format!("{COMMENT}\n{CUSTOM_BLOCK}"));
    assert!(COMMENT.starts_with("# multitrack_*:"));
}

#[test]
fn parse_of_empty_or_unrelated_text_gives_the_defaults() {
    assert_eq!(MultitrackPrefs::parse(""), MultitrackPrefs::default());
    assert_eq!(MultitrackPrefs::parse("\n\n   \n"), MultitrackPrefs::default());
    let other = "# WavCraft settings.\nsession_folder = /home/user/sessions\ncrossfade_edge_ms = 9\nno equals sign here\n";
    assert_eq!(MultitrackPrefs::parse(other), MultitrackPrefs::default());
}

#[test]
fn parse_reads_all_three_keys_and_ignores_the_others() {
    let text = format!("# WavCraft settings.\nsession_folder = /home/user/sessions\n{CUSTOM_BLOCK}output_device = Speakers\n");
    assert_eq!(MultitrackPrefs::parse(&text), custom());
    let spaced = "  multitrack_track_height   =   120  \n\tmultitrack_clip_crossfade_ms=0\nmultitrack_clip_color = CLIP\n";
    let p = MultitrackPrefs::parse(spaced);
    assert_eq!((p.track_height(), p.clip_crossfade_ms(), p.clip_color()), (120, 0, ClipColorMode::Clip));
}

#[test]
fn parse_with_bad_values_keeps_the_default_for_just_that_key() {
    let bad_all = "multitrack_track_height = abc\nmultitrack_clip_crossfade_ms = 99999\nmultitrack_clip_color = purple\n";
    assert_eq!(MultitrackPrefs::parse(bad_all), MultitrackPrefs::default());
    let one_good = "multitrack_track_height = 300\nmultitrack_clip_crossfade_ms = -4\nmultitrack_clip_color = \n";
    let p = MultitrackPrefs::parse(one_good);
    assert_eq!((p.track_height(), p.clip_crossfade_ms(), p.clip_color()), (300, 5, ClipColorMode::Track));
    let out_of_range = "multitrack_track_height = 441\nmultitrack_clip_crossfade_ms = 1001\n";
    assert_eq!(MultitrackPrefs::parse(out_of_range), MultitrackPrefs::default());
}

#[test]
fn parse_ignores_comments_and_the_last_good_line_wins() {
    let text = "# multitrack_track_height = 300\nmultitrack_track_height = 100\nmultitrack_track_height = 150\nmultitrack_track_height = oops\n";
    assert_eq!(MultitrackPrefs::parse(text).track_height(), 150);
    let after_junk = "no equals sign here\n\n# a comment\nmultitrack_track_height = 120\n";
    assert_eq!(MultitrackPrefs::parse(after_junk).track_height(), 120);
}

#[test]
fn to_text_then_parse_is_a_round_trip() {
    for p in [MultitrackPrefs::default(), custom()] {
        assert_eq!(MultitrackPrefs::parse(&p.to_text()), p);
    }
    let mut edge = MultitrackPrefs::default();
    edge.set("multitrack_track_height", "16").unwrap();
    edge.set("multitrack_clip_crossfade_ms", "1000").unwrap();
    assert_eq!(MultitrackPrefs::parse(&edge.to_text()), edge);
    let mut edge = MultitrackPrefs::default();
    edge.set("multitrack_track_height", "440").unwrap();
    edge.set("multitrack_clip_crossfade_ms", "0").unwrap();
    assert_eq!(MultitrackPrefs::parse(&edge.to_text()), edge);
}

#[test]
fn merge_into_keeps_other_lines_and_replaces_ours() {
    let existing = "session_folder = /home/user/s\nmultitrack_track_height = 300\n# note\nmultitrack_clip_color = clip\ncrossfade_edge_ms = 9\n";
    let merged = MultitrackPrefs::default().merge_into(existing);
    assert_eq!(merged, format!("session_folder = /home/user/s\n# note\ncrossfade_edge_ms = 9\n{COMMENT}\n{DEFAULT_BLOCK}"));
    let merged = custom().merge_into(existing);
    assert_eq!(merged, format!("session_folder = /home/user/s\n# note\ncrossfade_edge_ms = 9\n{COMMENT}\n{CUSTOM_BLOCK}"));
}

#[test]
fn merge_into_keeps_the_other_lines_exactly_as_they_were() {
    let merged = custom().merge_into("  indented = 2  \n\n\t# tabbed comment\nlast = 3");
    assert_eq!(merged, format!("  indented = 2  \n\n\t# tabbed comment\nlast = 3\n{COMMENT}\n{CUSTOM_BLOCK}"));
}

#[test]
fn merge_into_handles_empty_and_unterminated_text_and_is_repeatable() {
    let p = custom();
    assert_eq!(p.merge_into(""), p.to_text());
    assert_eq!(p.merge_into("a = 1"), format!("a = 1\n{}", p.to_text()));
    assert_eq!(p.merge_into("a = 1\n"), format!("a = 1\n{}", p.to_text()));
    let once = p.merge_into("a = 1\n");
    assert_eq!(p.merge_into(&once), once);
    let mut q = p.clone();
    q.set("multitrack_track_height", "50").unwrap();
    let again = q.merge_into(&once);
    assert_eq!(again.matches("multitrack_track_height").count(), 1);
    assert_eq!(again.matches(COMMENT).count(), 1);
    assert_eq!(MultitrackPrefs::parse(&again), q);
}

#[test]
fn the_existing_settings_ignore_our_lines_and_do_not_write_them() {
    let text = format!("session_folder = /home/user/s\n{COMMENT}\n{CUSTOM_BLOCK}");
    let s = Settings::parse(&text);
    let mut want = Settings::default();
    want.set("session_folder", "/home/user/s").unwrap();
    assert_eq!(s, want);
    assert!(!Settings::default().to_text().contains("multitrack"));
    assert!(Settings::default().get("multitrack_track_height").is_err());
}
