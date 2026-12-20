use super::super::codec::{Parsed, ParsedStep};
use super::scan::info_of;
use super::{RecoverError, discard, recoverable_sessions};
use crate::doc::SourceFormat;

#[test]
fn info_of_summarizes_cursor_step_and_frames() {
    let parsed = Parsed {
        next_id: 2,
        blocks: Vec::new(),
        chans: vec![vec![(0, 0, 120), (0, 0, 80)], vec![(0, 0, 200)]],
        sources: vec![SourceFormat::synthetic(48_000, 2)],
        steps: vec![
            ParsedStep { label: "Open".to_string(), rate: 48_000, source: 0, chans: vec![0, 1] },
            ParsedStep { label: "Trim".to_string(), rate: 44_100, source: 0, chans: vec![0] },
        ],
        cursor: 1,
        extras: Vec::new(),
        marks: Vec::new(),
        mark_items: Vec::new(),
    };
    let info = info_of(&parsed);
    assert_eq!(info.labels, vec!["Open".to_string(), "Trim".to_string()]);
    assert_eq!(info.cursor, 1);
    assert_eq!(info.frames, 200);
    assert_eq!(info.channels, 1);
    assert_eq!(info.sample_rate, 44_100);
}

#[test]
fn recover_error_display_matches_inner_message() {
    assert_eq!(RecoverError::InUse("busy".into()).to_string(), "busy");
    assert_eq!(RecoverError::NotOurs("foreign".into()).to_string(), "foreign");
    assert_eq!(RecoverError::Journal("corrupt".into()).to_string(), "corrupt");
}

#[test]
fn recoverable_sessions_on_missing_dir_is_empty() {
    let missing = std::env::temp_dir().join(format!("wavcraft-recover-missing-{}", std::process::id()));
    assert!(recoverable_sessions(&missing).is_empty());
}

#[test]
fn discard_refuses_directory_without_lock_file() {
    let dir = std::env::temp_dir().join(format!("wavcraft-recover-nolock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let err = discard(&dir);
    assert!(matches!(err, Err(RecoverError::NotOurs(_))));
    let _ = std::fs::remove_dir_all(&dir);
}
