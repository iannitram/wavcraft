//! Tests for `ClipColorMode` and `MultitrackPrefs::set` validation and trimming.

use wavcraft_core::settings::multitrack::{ClipColorMode, MultitrackPrefs};

use super::custom;

#[test]
fn clip_color_takes_track_or_clip_in_any_letter_case() {
    for (text, want) in
        [("track", ClipColorMode::Track), ("clip", ClipColorMode::Clip), ("Clip", ClipColorMode::Clip), (" TRACK ", ClipColorMode::Track)]
    {
        let mut p = custom();
        p.set("multitrack_clip_color", text).unwrap();
        assert_eq!(p.clip_color(), want, "{text:?}");
    }
    for text in ["", "rainbow", "tracks", "clips", "cl ip"] {
        let mut p = custom();
        let err = p.set("multitrack_clip_color", text).unwrap_err();
        assert!(err.contains("track or clip"), "{text:?}: {err}");
        assert_eq!(p.clip_color(), ClipColorMode::Clip, "{text:?}");
    }
}

#[test]
fn clip_color_mode_words() {
    assert_eq!(ClipColorMode::Track.as_str(), "track");
    assert_eq!(ClipColorMode::Clip.as_str(), "clip");
    assert_eq!(ClipColorMode::from_text("track"), Some(ClipColorMode::Track));
    assert_eq!(ClipColorMode::from_text("CLIP"), Some(ClipColorMode::Clip));
    assert_eq!(ClipColorMode::from_text("  clip\t"), Some(ClipColorMode::Clip));
    assert_eq!(ClipColorMode::from_text("trackclip"), None);
    assert_eq!(ClipColorMode::from_text(""), None);
}

#[test]
fn a_bad_value_or_unknown_key_changes_nothing() {
    let mut p = custom();
    let before = p.clone();
    assert!(p.set("multitrack_track_height", "9999").is_err());
    assert!(p.set("multitrack_clip_crossfade_ms", "9999").is_err());
    assert!(p.set("multitrack_clip_color", "purple").is_err());
    let err = p.set("crossfade_edge_ms", "7").unwrap_err();
    assert!(err.contains("unknown"), "{err}");
    assert!(err.contains("multitrack_clip_crossfade_ms"), "{err}");
    assert!(p.set("", "7").is_err());
    assert_eq!(p, before);
}

#[test]
fn set_trims_the_value() {
    let mut p = MultitrackPrefs::default();
    p.set("multitrack_track_height", "  120 ").unwrap();
    p.set("multitrack_clip_crossfade_ms", "\t30\t").unwrap();
    assert_eq!(p.track_height(), 120);
    assert_eq!(p.clip_crossfade_ms(), 30);
}
