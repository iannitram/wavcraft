//! Control-channel token file creation and owner-only permission checks.

use std::io::Write;
use std::path::Path;

/// The token in `path`, or a new one written there (Codex review CX-W4/W5, 2026-10-19):
/// - a new token is 32 bytes from the operating system's CSPRNG as 64 hex digits; no random
///   bytes, no control channel (fail closed);
/// - it is written with exclusive create (never through a link), owner-only: mode 0600 on Unix,
///   an owner-only ACL on Windows (protected, one entry: the SID of this process's user), and the
///   file is removed if that fails;
/// - an existing file is used only when it is a plain file (not a link), only its owner can read
///   it, and it holds at least 64 hex digits. Anything else is refused.
pub(super) fn token(path: &Path) -> std::io::Result<String> {
    use std::io::{Error, ErrorKind};
    match std::fs::symlink_metadata(path) {
        Ok(meta) => {
            if !meta.file_type().is_file() {
                return Err(Error::new(ErrorKind::InvalidInput, "the token file is a link or not a file; refused"));
            }
            check_private(path, &meta)?;
            let t = std::fs::read_to_string(path)?.trim().to_string();
            if t.len() < 64 || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Error::new(ErrorKind::InvalidData, "the token file does not hold a token of 64 hex digits; refused"));
            }
            Ok(t)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let t = wavcraft_core::random::hex(32)?;
            write_private(path, &t)?;
            Ok(t)
        }
        Err(e) => Err(e),
    }
}

/// Unix: only the owner may read or write it (no group or other bits).
#[cfg(unix)]
fn check_private(_path: &Path, meta: &std::fs::Metadata) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if meta.permissions().mode() & 0o077 != 0 {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "others can read the token file; refused (make it 0600)"));
    }
    Ok(())
}

/// Windows: an existing token file is used only when its DACL is protected (nothing inherited)
/// and every allow entry is this process's user (by SID). Anything else is refused, as on Unix;
/// it is never repaired, since others may already have read it (the Windows dev machine's check of wavcraft#8).
#[cfg(not(unix))]
fn check_private(path: &Path, _meta: &std::fs::Metadata) -> std::io::Result<()> {
    match crate::win_acl::others_can_read(path)? {
        None => Ok(()),
        Some(why) => Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("others can read the token file ({why}); refused (delete it and a new one is made)"),
        )),
    }
}

#[cfg(unix)]
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
    f.write_all(text.as_bytes())
}

/// Windows: exclusive create, an owner-only DACL before the token goes in; on failure the file goes.
#[cfg(not(unix))]
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    if let Err(e) = crate::win_acl::set_owner_only(path) {
        drop(f);
        let _ = std::fs::remove_file(path);
        return Err(e);
    }
    f.write_all(text.as_bytes())
}
