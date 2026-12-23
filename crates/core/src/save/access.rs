//! Setting the access list and permission bits of a file about to replace another, on file
//! systems that may refuse either (vfat, shared folders): a refusal is let pass only when the new
//! file is left no more readable than it should be.

use std::fs::{self, File};
use std::io;
use std::os::unix::fs::PermissionsExt;

use super::acl;

/// The parts of a file [`give`] looks at and changes.
pub(super) trait Access {
    /// The permission bits now.
    fn mode(&self) -> io::Result<u32>;
    /// Replace the permission bits.
    fn set_mode(&self, mode: u32) -> io::Result<()>;
    /// Set the access list, or with `None` take away the one the folder gave.
    fn set_list(&self, list: Option<&[u8]>) -> io::Result<()>;
    /// Whether there is an access list.
    fn has_list(&self) -> io::Result<bool>;
}

impl Access for File {
    fn mode(&self) -> io::Result<u32> {
        Ok(self.metadata()?.permissions().mode() & 0o7777)
    }

    fn set_mode(&self, mode: u32) -> io::Result<()> {
        self.set_permissions(fs::Permissions::from_mode(mode))
    }

    fn set_list(&self, list: Option<&[u8]>) -> io::Result<()> {
        acl::write(self, list)
    }

    fn has_list(&self) -> io::Result<bool> {
        acl::present(self)
    }
}

/// Whether the file system does not support or does not permit what was asked (ENOTSUP, ENOSYS,
/// EPERM, EACCES, or EINVAL for a list naming users it cannot hold).
fn refused(e: &io::Error) -> bool {
    use io::ErrorKind::{InvalidInput, PermissionDenied, Unsupported};
    // ENOTSUP is its own number on macOS, and not one the standard library calls unsupported.
    matches!(e.kind(), PermissionDenied | Unsupported | InvalidInput) || e.raw_os_error() == Some(rustix::io::Errno::NOTSUP.raw_os_error())
}

/// Give `file` the access list `list` and the bits `mode`. `original` is the replaced file's bits
/// where they mean the same on `file` (same group, no list): when the bits cannot be set, `file`
/// may keep any that are within them, else within `mode`; anything wider is the error. A list
/// that cannot be set or taken away leaves the owner's bits only, so it lets nobody else in.
pub(super) fn give(file: &impl Access, mut mode: u32, list: Option<&[u8]>, mut original: Option<u32>) -> io::Result<()> {
    if let Err(e) = file.set_list(list) {
        if !refused(&e) {
            return Err(e);
        }
        if list.is_some() || file.has_list().unwrap_or(true) {
            log::warn!(target: "wavcraft_core::save", "decision: the access list could not be set ({e}); only the owner is let in");
            mode &= 0o700;
            original = None;
        }
    }
    // Nothing to change: do not ask a file system that refuses every chmod.
    if file.mode()? == mode {
        return Ok(());
    }
    match file.set_mode(mode) {
        Err(e) if refused(&e) && file.mode()? & 0o777 & !original.unwrap_or(mode) == 0 => {
            log::warn!(target: "wavcraft_core::save", "decision: the permissions could not be set ({e}); the file is no more readable");
            Ok(())
        }
        done => done,
    }
}

#[cfg(test)]
#[path = "access_tests.rs"]
mod tests;
