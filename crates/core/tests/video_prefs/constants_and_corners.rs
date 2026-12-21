//! Constants, defaults, get/set, and `OverlayCorner` parsing tests for `VideoPrefs`.

use wavcraft_core::settings::video::{
    DEFAULT_OVERLAY_SIZE, KEY_OVERLAY_CORNER, KEY_OVERLAY_SIZE, KEY_OVERLAY_TIMECODE, KEY_SPOT_FRAME_ON_SCRUB, KEYS, MAX_OVERLAY_SIZE,
    MIN_OVERLAY_SIZE, OverlayCorner, VideoPrefs,
};

use super::custom;

const CORNER_ERR: &str = "video_overlay_corner is top-left, top-right, bottom-left or bottom-right";

#[test]
fn the_constants_and_defaults_are_as_documented() {
    assert_eq!(MIN_OVERLAY_SIZE, 2);
    assert_eq!(MAX_OVERLAY_SIZE, 20);
    assert_eq!(DEFAULT_OVERLAY_SIZE, 5);
    assert_eq!(KEYS, ["video_overlay_timecode", "video_overlay_corner", "video_overlay_size", "video_spot_frame_on_scrub"]);
    assert_eq!(KEY_OVERLAY_TIMECODE, KEYS[0]);
    assert_eq!(KEY_OVERLAY_CORNER, KEYS[1]);
    assert_eq!(KEY_OVERLAY_SIZE, KEYS[2]);
    assert_eq!(KEY_SPOT_FRAME_ON_SCRUB, KEYS[3]);
    let p = VideoPrefs::default();
    assert!(!p.overlay_timecode());
    assert_eq!(p.overlay_corner(), OverlayCorner::BottomLeft);
    assert_eq!(p.overlay_size_percent(), 5);
    assert!(p.spot_frame_on_scrub());
    assert_eq!(OverlayCorner::default(), OverlayCorner::BottomLeft);
}

#[test]
fn get_reads_each_key_as_text() {
    let d = VideoPrefs::default();
    assert_eq!(d.get("video_overlay_timecode").unwrap(), "false");
    assert_eq!(d.get("video_overlay_corner").unwrap(), "bottom-left");
    assert_eq!(d.get("video_overlay_size").unwrap(), "5");
    assert_eq!(d.get("video_spot_frame_on_scrub").unwrap(), "true");
    let c = custom();
    assert_eq!(c.get("video_overlay_timecode").unwrap(), "true");
    assert_eq!(c.get("video_overlay_corner").unwrap(), "top-right");
    assert_eq!(c.get("video_overlay_size").unwrap(), "12");
    assert_eq!(c.get("video_spot_frame_on_scrub").unwrap(), "false");
}

#[test]
fn set_changes_the_value_the_getters_and_get_report() {
    let mut p = VideoPrefs::default();
    p.set("video_overlay_timecode", "true").unwrap();
    assert!(p.overlay_timecode());
    assert_eq!(p.get("video_overlay_timecode").unwrap(), "true");
    p.set("video_overlay_corner", "bottom-right").unwrap();
    assert_eq!(p.overlay_corner(), OverlayCorner::BottomRight);
    assert_eq!(p.get("video_overlay_corner").unwrap(), "bottom-right");
    p.set("video_overlay_size", "9").unwrap();
    assert_eq!(p.overlay_size_percent(), 9);
    assert_eq!(p.get("video_overlay_size").unwrap(), "9");
    p.set("video_spot_frame_on_scrub", "false").unwrap();
    assert!(!p.spot_frame_on_scrub());
    assert_eq!(p.get("video_spot_frame_on_scrub").unwrap(), "false");
    // Each key changed only itself.
    assert_eq!(p.get("video_overlay_timecode").unwrap(), "true");
    assert_eq!(p.get("video_overlay_corner").unwrap(), "bottom-right");
}

#[test]
fn each_corner_word_round_trips_and_is_spelled_as_documented() {
    let all = [
        (OverlayCorner::TopLeft, "top-left"),
        (OverlayCorner::TopRight, "top-right"),
        (OverlayCorner::BottomLeft, "bottom-left"),
        (OverlayCorner::BottomRight, "bottom-right"),
    ];
    for (corner, word) in all {
        assert_eq!(corner.as_str(), word);
        assert_eq!(OverlayCorner::from_text(word), Some(corner));
    }
}

#[test]
fn corner_text_ignores_case_and_spaces_and_refuses_anything_else() {
    assert_eq!(OverlayCorner::from_text("  Top-RIGHT "), Some(OverlayCorner::TopRight));
    assert_eq!(OverlayCorner::from_text("BOTTOM-LEFT"), Some(OverlayCorner::BottomLeft));
    for bad in ["", "top", "left", "center", "bottom_left", "top left", "top-left-ish", "1"] {
        assert_eq!(OverlayCorner::from_text(bad), None, "{bad:?}");
    }
}

#[test]
fn a_bad_corner_is_refused_with_its_message_and_changes_nothing() {
    let mut p = custom();
    let before = p.clone();
    let err = p.set("video_overlay_corner", "center").unwrap_err();
    assert!(err.contains(CORNER_ERR), "{err}");
    let err = p.set("video_overlay_corner", "").unwrap_err();
    assert!(err.contains(CORNER_ERR), "{err}");
    assert_eq!(p, before);
}
