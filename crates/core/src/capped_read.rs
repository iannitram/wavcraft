//! Bounded whole-file reads for small side files (takes, peak caches, the shortcut file). The
//! size is taken from the handle that was opened, not from a second look at the path, and the
//! read itself is capped, so a file that grows, or a special file that reports no length, can't
//! make the read allocate without limit.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

#[cfg(test)]
mod tests;

/// The whole of the file at `path`, if it is no larger than `max` bytes. The length is checked
/// on the opened handle, and at most `max + 1` bytes are read, so a file that is larger than
/// `max` is an error even when it reports a small length (a pipe, a device or a file that grew
/// after it was opened). A missing file is an error of kind `NotFound`, as from `File::open`.
pub fn read_capped(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let reported = file.metadata()?.len();
    if reported > max {
        return Err(too_large(max));
    }
    let mut bytes = Vec::new();
    file.take(max.saturating_add(1)).read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max {
        return Err(too_large(max));
    }
    Ok(bytes)
}

/// The error for a file over the limit.
fn too_large(max: u64) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("the file is larger than the {max}-byte limit"))
}
