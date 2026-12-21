//! Unit tests for window argument parsing and viewport builder defaults.

use std::ffi::OsString;

use super::*;

/// Parses string slices into window [`Args`].
fn args(a: &[&str]) -> Args {
    parse_args(a.iter().map(OsString::from))
}

#[test]
fn the_session_dir_flag_and_the_file_in_any_order() {
    let both = Args { file: Some("a.wav".into()), session_dir: Some("D:/s".into()), reset_preferences: false };
    assert_eq!(args(&["--session-dir", "D:/s", "a.wav"]), both);
    assert_eq!(args(&["a.wav", "--session-dir=D:/s"]), both);
    assert_eq!(args(&["a.wav"]), Args { file: Some("a.wav".into()), ..Args::default() });
    assert_eq!(args(&[]), Args::default());
    assert_eq!(args(&["--session-dir"]), Args::default());
    assert!(args(&["--reset-preferences", "a.wav"]).reset_preferences);
    assert!(!args(&["a.wav"]).reset_preferences);
}

#[test]
fn viewport_sets_app_id_and_icon() {
    let vp = viewport_builder();
    assert_eq!(vp.app_id.as_deref(), Some("app.wavcraft.WavCraft"));
    assert!(vp.icon.is_some());
}
