//! Tests for `MultitrackPrefs` constants, defaults, `get`, and numeric bounds.

use wavcraft_core::settings::multitrack::{
    ClipColorMode, DEFAULT_CLIP_CROSSFADE_MS, DEFAULT_TRACK_HEIGHT, KEYS, MAX_CLIP_CROSSFADE_MS, MAX_TRACK_HEIGHT, MIN_TRACK_HEIGHT, MultitrackPrefs,
};

use super::custom;

#[test]
fn the_constants_and_defaults_are_as_documented() {
    assert_eq!(MIN_TRACK_HEIGHT, 16);
    assert_eq!(MAX_TRACK_HEIGHT, 440);
    assert_eq!(DEFAULT_TRACK_HEIGHT, 88);
    assert_eq!(DEFAULT_CLIP_CROSSFADE_MS, 5);
    assert_eq!(MAX_CLIP_CROSSFADE_MS, 1000);
    assert_eq!(KEYS, ["multitrack_track_height", "multitrack_clip_crossfade_ms", "multitrack_clip_color"]);
    let d = MultitrackPrefs::default();
    assert_eq!(d.track_height(), 88);
    assert_eq!(d.clip_crossfade_ms(), 5);
    assert_eq!(d.clip_color(), ClipColorMode::Track);
}

#[test]
fn get_reads_each_key_as_text_and_an_unknown_key_is_an_error() {
    let d = MultitrackPrefs::default();
    assert_eq!(d.get("multitrack_track_height").unwrap(), "88");
    assert_eq!(d.get("multitrack_clip_crossfade_ms").unwrap(), "5");
    assert_eq!(d.get("multitrack_clip_color").unwrap(), "track");
    let c = custom();
    assert_eq!(c.get("multitrack_track_height").unwrap(), "200");
    assert_eq!(c.get("multitrack_clip_crossfade_ms").unwrap(), "40");
    assert_eq!(c.get("multitrack_clip_color").unwrap(), "clip");
    let err = d.get("crossfade_edge_ms").unwrap_err();
    assert!(err.contains("unknown"), "{err}");
    assert!(err.contains("multitrack_track_height, multitrack_clip_crossfade_ms, multitrack_clip_color"), "{err}");
}

#[test]
fn track_height_accepts_16_to_440_points_and_nothing_else() {
    for (text, ok) in [("15", false), ("16", true), ("17", true), ("439", true), ("440", true), ("441", false)] {
        let mut p = MultitrackPrefs::default();
        let r = p.set("multitrack_track_height", text);
        assert_eq!(r.is_ok(), ok, "{text}");
        if ok {
            assert_eq!(p.track_height().to_string(), text);
            assert_eq!(p.get("multitrack_track_height").unwrap(), text);
        } else {
            assert!(r.unwrap_err().contains("16 to 440"), "{text}");
            assert_eq!(p.track_height(), 88, "{text}");
        }
    }
    for text in ["", "abc", "-1", "88.5", "65536", "70000", "1e2", "0x20"] {
        let mut p = MultitrackPrefs::default();
        let err = p.set("multitrack_track_height", text).unwrap_err();
        assert!(err.contains("16 to 440"), "{text:?}: {err}");
        assert_eq!(p.track_height(), 88, "{text:?}");
    }
}

#[test]
fn clip_crossfade_accepts_0_to_1000_ms_and_nothing_else() {
    for (text, ok) in [("-1", false), ("0", true), ("1", true), ("999", true), ("1000", true), ("1001", false)] {
        let mut p = MultitrackPrefs::default();
        let r = p.set("multitrack_clip_crossfade_ms", text);
        assert_eq!(r.is_ok(), ok, "{text}");
        if ok {
            assert_eq!(p.clip_crossfade_ms().to_string(), text);
            assert_eq!(p.get("multitrack_clip_crossfade_ms").unwrap(), text);
        } else {
            assert!(r.unwrap_err().contains("0 to 1000"), "{text}");
            assert_eq!(p.clip_crossfade_ms(), 5, "{text}");
        }
    }
    for text in ["", "abc", "1.5", "4294967296", "1e2"] {
        let mut p = MultitrackPrefs::default();
        let err = p.set("multitrack_clip_crossfade_ms", text).unwrap_err();
        assert!(err.contains("0 to 1000"), "{text:?}: {err}");
        assert_eq!(p.clip_crossfade_ms(), 5, "{text:?}");
    }
}
