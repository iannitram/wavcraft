//! The file a save replaces: a symbolic link is followed to the file it points to, and on Unix
//! the replacement is given that file's permission bits, never more.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

/// The file a save of `target` replaces: `target` itself, or for a symbolic link the file at the
/// end of its chain, so the link stays and the temporary file is made beside the real file. A
/// link to nothing and a link loop are errors.
pub(super) fn resolve(target: &Path) -> io::Result<PathBuf> {
    if !fs::symlink_metadata(target).is_ok_and(|m| m.file_type().is_symlink()) {
        return Ok(target.to_path_buf());
    }
    fs::canonicalize(target).map_err(|e| {
        let why = if e.kind() == io::ErrorKind::NotFound {
            "it is a link to a file that does not exist".to_string()
        } else {
            format!("its link cannot be followed, it may point back to itself: {e}")
        };
        io::Error::new(e.kind(), format!("{} was not saved: {why}", target.display()))
    })
}

/// Give `file`, about to be renamed over `real`, the permission bits `real` has now (only the
/// owner's when `owner_only`). A `real` that does not exist leaves `file` as it was made. When
/// `real`'s group cannot be given to `file`, the group gets no more than everyone else does.
#[cfg(unix)]
pub(super) fn keep_access(real: &Path, file: &File, owner_only: bool) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, fchown};
    let old = match fs::metadata(real) {
        Ok(m) if m.is_file() => m,
        Ok(_) => return Ok(()), // not a file: the rename refuses it
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let mut mode = old.mode() & if owner_only { 0o600 } else { 0o777 };
    let new = file.metadata()?;
    if new.gid() != old.gid() && fchown(file, None, Some(old.gid())).is_err() {
        mode &= !0o070 | ((mode & 0o007) << 3);
    }
    if new.mode() & 0o777 != mode {
        file.set_permissions(fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}

/// Elsewhere the new file takes its folder's access list, as it always has.
#[cfg(not(unix))]
pub(super) fn keep_access(_real: &Path, _file: &File, _owner_only: bool) -> io::Result<()> {
    Ok(())
}
