use super::super::codec::{Parsed, ParsedStep};
use super::error::lock_owned_session;
use super::scan::info_of;
use super::{RecoverError, discard, recoverable_sessions};
use crate::doc::SourceFormat;
use crate::store::{HELD_FILE, LOCK_FILE, machine_id};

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

/// A session folder of this machine with no journal.
fn a_session(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-recover-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(LOCK_FILE), format!("app=wavcraft\nmachine={}\n", machine_id())).unwrap();
    std::fs::write(dir.join(HELD_FILE), b"").unwrap();
    dir
}

#[test]
fn a_lock_held_for_a_moment_by_a_scan_does_not_refuse_the_session() {
    let dir = a_session("probe");
    let probe = std::fs::File::open(dir.join(HELD_FILE)).unwrap();
    probe.try_lock().unwrap();
    let scan = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(40));
        drop(probe);
    });
    let taken = lock_owned_session(&dir);
    scan.join().unwrap();
    assert!(taken.is_ok(), "{taken:?}");
    drop(taken);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_session_a_program_keeps_locked_is_still_in_use() {
    let dir = a_session("kept");
    let program = std::fs::File::open(dir.join(HELD_FILE)).unwrap();
    program.try_lock().unwrap();
    assert!(matches!(lock_owned_session(&dir), Err(RecoverError::InUse(_))));
    drop(program);
    std::fs::remove_dir_all(&dir).unwrap();
}
