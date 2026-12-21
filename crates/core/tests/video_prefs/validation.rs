//! Boolean, overlay-size, whitespace, and unknown-key validation tests for `VideoPrefs`.

use wavcraft_core::settings::video::{OverlayCorner, VideoPrefs};

use super::custom;

const SIZE_ERR: &str = "video_overlay_size is a whole number of percent of the picture height, 2 to 20";
const TIMECODE_ERR: &str = "video_overlay_timecode is true or false";
const SPOT_ERR: &str = "video_spot_frame_on_scrub is true or false";

#[test]
fn booleans_accept_true_and_false_in_any_case_with_spaces() {
    let mut p = VideoPrefs::default();
    p.set("video_overlay_timecode", " TRUE ").unwrap();
    assert!(p.overlay_timecode());
    p.set("video_overlay_timecode", "False").unwrap();
    assert!(!p.overlay_timecode());
    p.set("video_spot_frame_on_scrub", "false").unwrap();
    assert!(!p.spot_frame_on_scrub());
    p.set("video_spot_frame_on_scrub", " True").unwrap();
    assert!(p.spot_frame_on_scrub());
}

#[test]
fn a_bad_boolean_is_refused_with_its_message_and_changes_nothing() {
    let mut p = custom();
    let before = p.clone();
    for bad in ["yes", "no", "1", "0", "on", "", "truee", "tru"] {
        let err = p.set("video_overlay_timecode", bad).unwrap_err();
        assert!(err.contains(TIMECODE_ERR), "{bad:?}: {err}");
        let err = p.set("video_spot_frame_on_scrub", bad).unwrap_err();
        assert!(err.contains(SPOT_ERR), "{bad:?}: {err}");
    }
    assert_eq!(p, before);
}

#[test]
fn the_size_accepts_2_to_20_and_refuses_one_step_outside() {
    let mut p = VideoPrefs::default();
    // Lower bound at n-1, n, n+1.
    let err = p.set("video_overlay_size", "1").unwrap_err();
    assert!(err.contains(SIZE_ERR), "{err}");
    assert_eq!(p.overlay_size_percent(), 5);
    p.set("video_overlay_size", "2").unwrap();
    assert_eq!(p.overlay_size_percent(), 2);
    p.set("video_overlay_size", "3").unwrap();
    assert_eq!(p.overlay_size_percent(), 3);
    // Upper bound at n-1, n, n+1.
    p.set("video_overlay_size", "19").unwrap();
    assert_eq!(p.overlay_size_percent(), 19);
    p.set("video_overlay_size", "20").unwrap();
    assert_eq!(p.overlay_size_percent(), 20);
    let err = p.set("video_overlay_size", "21").unwrap_err();
    assert!(err.contains(SIZE_ERR), "{err}");
    assert_eq!(p.overlay_size_percent(), 20);
}

#[test]
fn a_bad_size_is_refused_with_its_message_and_changes_nothing() {
    let mut p = custom();
    let before = p.clone();
    for bad in ["0", "255", "256", "300", "-1", "-5", "abc", "", "5.5", "1e1", "ten", "5 %"] {
        let err = p.set("video_overlay_size", bad).unwrap_err();
        assert!(err.contains(SIZE_ERR), "{bad:?}: {err}");
    }
    assert_eq!(p, before);
}

#[test]
fn set_ignores_spaces_around_the_value() {
    let mut p = VideoPrefs::default();
    p.set("video_overlay_size", "  7 ").unwrap();
    assert_eq!(p.overlay_size_percent(), 7);
    p.set("video_overlay_corner", " top-left ").unwrap();
    assert_eq!(p.overlay_corner(), OverlayCorner::TopLeft);
}

#[test]
fn an_unknown_key_is_an_error_for_get_and_set() {
    let mut p = custom();
    let before = p.clone();
    let keys = "the keys are video_overlay_timecode, video_overlay_corner, video_overlay_size, video_spot_frame_on_scrub";
    for key in ["video_overlay_colour", "session_folder", "crossfade_edge_ms", "", "VIDEO_OVERLAY_SIZE"] {
        let err = p.set(key, "5").unwrap_err();
        assert!(err.contains("unknown video preference"), "{key:?}: {err}");
        assert!(err.contains(keys), "{key:?}: {err}");
        let err = p.get(key).unwrap_err();
        assert!(err.contains("unknown video preference"), "{key:?}: {err}");
        assert!(err.contains(keys), "{key:?}: {err}");
    }
    assert_eq!(p, before);
}
