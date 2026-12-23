//! A new folder only its owner can read, for audio that has to pass through a shared place such
//! as the system temp folder.

use std::fs::DirBuilder;
use std::io;
use std::path::{Path, PathBuf};

/// Make a new folder in `parent` named `<prefix>-<random>` (0700 on Unix; on Windows it
/// inherits `parent`'s access list). A folder or link already at a name is never used.
pub fn create_private_dir(parent: &Path, prefix: &str) -> io::Result<PathBuf> {
    for _ in 0..16 {
        let path = parent.join(format!("{prefix}-{}", crate::random::hex(8)?));
        let mut dir = DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            dir.mode(0o700);
        }
        match dir.create(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free name for a private folder"))
}
