use std::path::{Path, PathBuf};

use wavcraft_core::doc::rec_edit::{RecMode, RecTarget};

use super::parse::parse_flag;
use super::{DEFAULT_PREROLL_MS, Max, StartOpts, mic_blocked_hint, open_error_text, parse_start_args, record_dir_from};

#[test]
fn max_display_formats_seconds_and_frames() {
    assert_eq!(Max::Secs(15).to_string(), "15 s");
    assert_eq!(Max::Frames(48_000).to_string(), "48000 frames");
}

#[test]
fn parse_flag_accepts_known_values_and_rejects_others() {
    for truthy in ["1", "on", "true", "yes"] {
        assert_eq!(parse_flag(truthy), Some(true), "{truthy}");
    }
    for falsy in ["0", "off", "false", "no"] {
        assert_eq!(parse_flag(falsy), Some(false), "{falsy}");
    }
    for bad in ["", "maybe", "TRUE", "2"] {
        assert_eq!(parse_flag(bad), None, "{bad}");
    }
}

#[test]
fn parse_start_args_validates_options_and_defaults() {
    assert_eq!(DEFAULT_PREROLL_MS, 2000);
    let (_, opts) = parse_start_args("mode=punch channel=both preroll=750 monitor=on", 0).unwrap();
    assert_eq!(
        opts,
        StartOpts {
            max_secs: None,
            delay_secs: None,
            mode: Some(RecMode::Punch),
            target: Some(RecTarget::Both),
            preroll_ms: Some(750),
            monitor: Some(true),
        }
    );
    assert_eq!(parse_start_args("at=950", 1000).unwrap().1.delay_secs, Some(0));
    assert!(parse_start_args("preroll=500", 0).is_err());
    assert!(parse_start_args("mode=insert at=1050", 1000).is_err());
    assert!(parse_start_args("max=0", 0).is_err());
}

#[test]
fn record_dir_from_prefers_env_then_preference_then_default() {
    assert_eq!(record_dir_from(Some(PathBuf::from("/env")), Some(Path::new("/pref")), Some(PathBuf::from("/def"))), Ok(PathBuf::from("/env")));
    assert_eq!(record_dir_from(None, Some(Path::new("/pref")), Some(PathBuf::from("/def"))), Ok(PathBuf::from("/pref")));
    assert_eq!(record_dir_from(None, None, Some(PathBuf::from("/def"))), Ok(PathBuf::from("/def")));
    assert!(record_dir_from(None, None, None).is_err());
}

#[test]
fn mic_blocked_hint_triggers_only_for_silent_macos_after_two_seconds() {
    let hint = mic_blocked_hint("macos", 96_000, 48_000, 0.0).expect("hint on silent macOS take");
    assert!(hint.contains("Privacy & Security"), "{hint}");
    assert!(mic_blocked_hint("macos", 95_999, 48_000, 0.0).is_none());
    assert!(mic_blocked_hint("macos", 96_000, 48_000, 0.001).is_none());
    assert!(mic_blocked_hint("macos", 96_000, 0, 0.0).is_none());
    assert!(mic_blocked_hint("linux", 96_000, 48_000, 0.0).is_none());
}

#[test]
fn open_error_text_appends_permission_only_on_macos() {
    let mac = open_error_text("macos", "device busy");
    assert!(mac.starts_with("device busy. "), "{mac}");
    assert!(mac.contains("Privacy & Security"), "{mac}");
    assert_eq!(open_error_text("windows", "device busy"), "device busy");
}
