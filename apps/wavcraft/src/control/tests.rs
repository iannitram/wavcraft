use super::token::token;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-token-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_new_token_is_64_hex_digits_in_an_owner_only_file() {
    let dir = scratch("new");
    let path = dir.join("control.token");
    let t = token(&path).unwrap();
    assert_eq!(t.len(), 64);
    assert!(t.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(token(&path).unwrap(), t, "the same file gives the same token");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Codex review CX-W5 (2026-10-19): an existing token file that others can read is refused
/// (anyone who read it could drive the app), and so is a link.
#[cfg(unix)]
#[test]
fn cx_w5_a_token_file_others_can_read_or_a_link_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("refuse");
    let open = dir.join("open.token");
    std::fs::write(&open, "a".repeat(64)).unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(token(&open).is_err(), "world-readable");
    let real = dir.join("real.token");
    std::fs::write(&real, "b".repeat(64)).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    let link = dir.join("link.token");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert!(token(&link).is_err(), "a link");
    // A link to nowhere must not be created through either.
    let dangling = dir.join("dangling.token");
    std::os::unix::fs::symlink(dir.join("made-through-link"), &dangling).unwrap();
    assert!(token(&dangling).is_err());
    assert!(!dir.join("made-through-link").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Windows dev machine's check of wavcraft#8 (2026-10-19): on Windows an existing token file whose ACL
/// lets others read it (inherited entries, or the Users group) is refused, not repaired.
#[cfg(windows)]
#[test]
fn cx_w5_windows_a_token_file_others_can_read_is_refused() {
    let dir = scratch("win-acl");
    let open = dir.join("open.token");
    std::fs::write(&open, "a".repeat(64)).unwrap();
    // Inherited entries from the folder, plus read for Users (S-1-5-32-545).
    let ok = std::process::Command::new("icacls").arg(&open).args(["/grant", "*S-1-5-32-545:(RX)"]).status().unwrap().success();
    assert!(ok);
    assert!(token(&open).is_err(), "readable by Users: refused");
    assert_eq!(std::fs::read_to_string(&open).unwrap(), "a".repeat(64), "not rewritten");
    // A token this code made is owner-only and is accepted the next time.
    let made = dir.join("made.token");
    let t = token(&made).unwrap();
    assert_eq!(token(&made).unwrap(), t);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Codex review CX-W4: a token too short to be ours (or empty) is refused, not used.
#[cfg(unix)]
#[test]
fn cx_w4_a_short_token_file_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("short");
    let path = dir.join("short.token");
    std::fs::write(&path, "1234").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(token(&path).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
