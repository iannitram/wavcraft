//! The file a save replaces: a symbolic link is followed to the file it points to, and on Unix
//! the replacement is given that file's permission bits, never more.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

#[cfg(unix)]
use super::{access, acl};

/// The file a save of `target` replaces: `target` itself, or for a symbolic link the file at the
/// end of its chain, so the link stays and the temporary file is made beside the real file. A
/// link to nothing, a link loop and a link to something that is not a file are errors.
pub(super) fn resolve(target: &Path) -> io::Result<PathBuf> {
    if !fs::symlink_metadata(target).is_ok_and(|m| m.file_type().is_symlink()) {
        return Ok(target.to_path_buf());
    }
    let real = fs::canonicalize(target).map_err(|e| {
        let why = if e.kind() == io::ErrorKind::NotFound {
            "it is a link to a file that does not exist".to_string()
        } else {
            format!("its link cannot be followed, it may point back to itself: {e}")
        };
        io::Error::new(e.kind(), format!("{} was not saved: {why}", target.display()))
    })?;
    // The rename would put a file where a device, a socket or a pipe was.
    if !fs::metadata(&real)?.is_file() {
        let why = format!("{} was not saved: its link points to something that is not a file", target.display());
        return Err(io::Error::new(io::ErrorKind::InvalidInput, why));
    }
    Ok(real)
}

/// Give `file`, about to be renamed over `real`, the permission bits and access list `real` has
/// now (only the owner's bits when `owner_only`). A `real` that does not exist leaves `file` as it
/// was made. When `real`'s group cannot be given to `file`, the bits are narrowed
/// ([`without_group`]) and a list is not carried over. A file system that refuses the bits or the
/// list fails the save only if the new file would be more readable ([`access::give`]).
#[cfg(unix)]
pub(super) fn keep_access(real: &Path, file: &File, owner_only: bool) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt, fchown};
    let old = match fs::metadata(real) {
        Ok(m) if m.is_file() => m,
        Ok(_) => return Ok(()), // no file whose bits could be kept
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let mut mode = old.mode() & if owner_only { 0o600 } else { 0o777 };
    let list = acl::read(real)?;
    // The group first: a list's entry for "the group" means the file's own group.
    let same_group = file.metadata()?.gid() == old.gid() || fchown(file, None, Some(old.gid())).is_ok();
    let carried = list.as_deref().filter(|_| same_group && !owner_only);
    if carried.is_none() {
        if !same_group {
            mode = without_group(mode);
        }
        if list.is_some() {
            mode &= 0o700; // the group bits were the list's mask, not what the group could do
        }
    }
    let original = (same_group && list.is_none()).then_some(old.mode() & 0o777);
    access::give(file, mode, carried, original)
}

/// Elsewhere the new file takes its folder's access list, as it always has.
#[cfg(not(unix))]
pub(super) fn keep_access(_real: &Path, _file: &File, _owner_only: bool) -> io::Result<()> {
    Ok(())
}

/// The bits for a file that could not keep its group: the group and everyone else both get only
/// what both had, since the old group's members now count as everyone else, and the reverse.
#[cfg(unix)]
fn without_group(mode: u32) -> u32 {
    let both = (mode >> 3) & mode & 0o007;
    (mode & 0o700) | (both << 3) | both
}

#[cfg(all(test, unix))]
mod tests {
    use super::without_group;

    #[test]
    fn a_lost_group_never_widens_what_anyone_may_do() {
        for (old, new) in [(0o640, 0o600), (0o604, 0o600), (0o664, 0o644), (0o755, 0o755), (0o660, 0o600), (0o646, 0o644)] {
            assert_eq!(without_group(old), new, "{old:o}");
        }
    }
}
