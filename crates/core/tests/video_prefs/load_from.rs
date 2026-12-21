//! Text-loading tests for `VideoPrefs::load_from`.

use wavcraft_core::settings::video::{OverlayCorner, VideoPrefs};

use super::custom;

#[test]
fn load_from_nothing_gives_the_defaults() {
    assert_eq!(VideoPrefs::load_from(""), VideoPrefs::default());
    assert_eq!(VideoPrefs::load_from("\n\n   \n"), VideoPrefs::default());
}

#[test]
fn load_from_reads_all_four_keys() {
    let text = "video_overlay_timecode = true\nvideo_overlay_corner = top-right\nvideo_overlay_size = 12\nvideo_spot_frame_on_scrub = false\n";
    assert_eq!(VideoPrefs::load_from(text), custom());
}

#[test]
fn load_from_keeps_the_default_for_each_bad_value() {
    let text = "video_overlay_timecode = maybe\nvideo_overlay_corner = center\nvideo_overlay_size = 99\nvideo_spot_frame_on_scrub = 7\n";
    assert_eq!(VideoPrefs::load_from(text), VideoPrefs::default());
}

#[test]
fn load_from_keeps_good_values_next_to_bad_ones() {
    let text = "video_overlay_timecode = true\nvideo_overlay_size = abc\nvideo_overlay_corner = top-left\nvideo_spot_frame_on_scrub =\n";
    let p = VideoPrefs::load_from(text);
    assert!(p.overlay_timecode());
    assert_eq!(p.overlay_corner(), OverlayCorner::TopLeft);
    assert_eq!(p.overlay_size_percent(), 5);
    assert!(p.spot_frame_on_scrub());
}

#[test]
fn load_from_ignores_comments_unknown_keys_and_lines_without_equals() {
    // Every odd line comes before the one good line, so a loader that stops at one would miss it.
    let text = "# video_overlay_size = 9\n\nvideo_overlay_size 9\nsession_folder = /home/user/sessions\ncrossfade_edge_ms = 9\nvideo_unknown = 1\nrandom words\nvideo_overlay_corner = top-right\n";
    let mut expected = VideoPrefs::default();
    expected.set("video_overlay_corner", "top-right").unwrap();
    assert_eq!(VideoPrefs::load_from(text), expected);
    assert_eq!(VideoPrefs::load_from(text).overlay_size_percent(), 5);
}

#[test]
fn load_from_ignores_spaces_around_keys_and_values_and_windows_line_ends() {
    let p = VideoPrefs::load_from("  video_overlay_size  =  9  \r\nvideo_overlay_timecode=true\r\n");
    assert_eq!(p.overlay_size_percent(), 9);
    assert!(p.overlay_timecode());
}

#[test]
fn load_from_takes_the_last_good_value_of_a_repeated_key() {
    assert_eq!(VideoPrefs::load_from("video_overlay_size = 7\nvideo_overlay_size = 9\n").overlay_size_percent(), 9);
    assert_eq!(VideoPrefs::load_from("video_overlay_size = 7\nvideo_overlay_size = 99\n").overlay_size_percent(), 7);
}
