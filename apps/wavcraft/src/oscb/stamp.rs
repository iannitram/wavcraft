//! File identity stamping for deduplicating OS clipboard entries.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// What was on the OS clipboard when we last looked: a file and when it was written.
pub(super) type Seen = (PathBuf, Option<SystemTime>);

/// The file's identity: its resolved path (the system hands paths back resolved, e.g. `/private/var`
/// for `/var`) and when it was written.
pub(super) fn stamp(path: &Path) -> Seen {
    (path.canonicalize().unwrap_or_else(|_| path.to_path_buf()), std::fs::metadata(path).and_then(|m| m.modified()).ok())
}
