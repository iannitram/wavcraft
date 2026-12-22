//! a287: the Video preferences (timecode overlay, spot frame) kept in the settings file's text.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use wavcraft_core::settings::video::{COMMENT, VideoPrefs};

#[path = "video_prefs/constants_and_corners.rs"]
mod constants_and_corners;
#[path = "video_prefs/load_from.rs"]
mod load_from;
#[path = "video_prefs/serialize_and_settings.rs"]
mod serialize_and_settings;
#[path = "video_prefs/validation.rs"]
mod validation;

/// Builds a non-default `VideoPrefs` fixture for round-trip and error tests.
fn custom() -> VideoPrefs {
    let mut p = VideoPrefs::default();
    p.set("video_overlay_timecode", "true").unwrap();
    p.set("video_overlay_corner", "top-right").unwrap();
    p.set("video_overlay_size", "12").unwrap();
    p.set("video_spot_frame_on_scrub", "false").unwrap();
    p
}

/// Returns the expected serialized text block for default `VideoPrefs`.
fn default_block() -> String {
    format!(
        "{COMMENT}\nvideo_overlay_timecode = false\nvideo_overlay_corner = bottom-left\nvideo_overlay_size = 5\nvideo_spot_frame_on_scrub = true\n"
    )
}

/// Returns the expected serialized text block for `custom()`.
fn custom_block() -> String {
    format!(
        "{COMMENT}\nvideo_overlay_timecode = true\nvideo_overlay_corner = top-right\nvideo_overlay_size = 12\nvideo_spot_frame_on_scrub = false\n"
    )
}
