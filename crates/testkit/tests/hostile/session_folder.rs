//! Session-folder vs unreadable-file error attribution tests (W8a).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

use wavcraft_core::doc::DocState;
use wavcraft_core::io::OpenError;
use wavcraft_core::settings::HOW_TO_CHANGE;

use super::{Header, TempDir, open_at, wav};

/// The error is the session folder's: it names `folder` and says how to choose another, and does
/// not blame the file.
fn assert_session_folder_error(result: Result<DocState, OpenError>, folder: &Path) {
    let err = result.expect_err("the open should fail");
    let text = err.to_string();
    match &err {
        OpenError::SessionFolder { folder: f, .. } => assert_eq!(f, folder, "{text}"),
        other => panic!("expected a session folder error, got {other:?}: {text}"),
    }
    assert!(text.contains("session folder") && text.contains(&folder.display().to_string()), "{text}");
    assert!(text.contains(HOW_TO_CHANGE), "{text}");
    assert!(!text.contains("cannot read the file"), "{text}");
}

/// W8a, on every platform: a session folder that can't be made (its parent is a file) is named
/// as the problem; a file that isn't there is still "cannot read the file".
#[test]
fn a_session_folder_that_cannot_be_made_is_named_not_the_file() {
    let dir = TempDir::new("folder-made");
    let good = dir.0.join("good.wav");
    std::fs::write(&good, wav(Header::good(), 4_000)).unwrap();
    let blocker = dir.0.join("a-file");
    std::fs::write(&blocker, b"not a folder").unwrap();
    let root = blocker.join("sessions");

    assert_session_folder_error(open_at(&good, &root), &root);

    // The other case: the source can't be read, the session folder is fine.
    let fine = TempDir::new("folder-made-sessions");
    let err = open_at(&dir.0.join("missing.wav"), &fine.0).expect_err("a missing file fails");
    assert!(matches!(err, OpenError::Io(_)), "{err:?}");
    assert!(err.to_string().starts_with("cannot read the file"), "{err}");
    // And it opens once the session folder is one that works.
    assert_eq!(open_at(&good, &fine.0).unwrap().len_frames(), 1_000);
}

/// W8a with permissions (Unix only: Windows' read-only attribute doesn't stop files being made in
/// a folder). A read-only session folder is named; an unreadable source file is "cannot read the
/// file". Running as root bypasses permissions, so the test checks that first and skips.
#[cfg(unix)]
#[test]
fn a_read_only_session_folder_and_an_unreadable_file_are_told_apart() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new("perms");
    let good = dir.0.join("good.wav");
    std::fs::write(&good, wav(Header::good(), 4_000)).unwrap();
    let root = dir.0.join("read-only-sessions");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o555)).unwrap();
    let probe = root.join("probe");
    if std::fs::write(&probe, b"x").is_ok() {
        let _ = std::fs::remove_file(&probe);
        let _ = std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755));
        eprintln!("skipped: a read-only folder can be written here (running as root?)");
        return;
    }

    let result = open_at(&good, &root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_session_folder_error(result, &root);

    // An unreadable source with a writable session folder.
    let secret = dir.0.join("secret.wav");
    std::fs::write(&secret, wav(Header::good(), 4_000)).unwrap();
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o000)).unwrap();
    let result = open_at(&secret, &root);
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o644)).unwrap();
    let err = result.expect_err("an unreadable file fails");
    assert!(matches!(err, OpenError::Io(_)), "{err:?}");
    assert!(err.to_string().starts_with("cannot read the file"), "{err}");
    // Nothing was left in the session folder by either failure.
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
}
