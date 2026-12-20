use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;

use crate::store::{HELD_FILE, LOCK_FILE, machine_id};

/// Why a session could not be recovered. Every file is as it was.
#[derive(Debug)]
pub enum RecoverError {
    /// A program is running this session (or the lock could not be taken).
    InUse(String),
    /// Not a session this machine made, or not a session folder.
    NotOurs(String),
    /// No journal, or one that cannot be read or does not fit the packs.
    Journal(String),
    Io(io::Error),
}

impl std::fmt::Display for RecoverError {
    /// Writes the underlying human-readable recovery error message.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RecoverError::InUse(s) | RecoverError::NotOurs(s) | RecoverError::Journal(s) => f.write_str(s),
            RecoverError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RecoverError {}

impl From<io::Error> for RecoverError {
    /// Wraps an I/O error into [`RecoverError::Io`].
    fn from(e: io::Error) -> Self {
        RecoverError::Io(e)
    }
}

/// Verifies that `dir` belongs to WavCraft on this machine and acquires an exclusive lock on `session.held`.
/// Returns [`RecoverError::NotOurs`] or [`RecoverError::InUse`] without modifying any files on failure.
pub(super) fn lock_owned_session(dir: &Path) -> Result<File, RecoverError> {
    let machine = machine_id();
    let lock = std::fs::read_to_string(dir.join(LOCK_FILE)).map_err(|e| RecoverError::NotOurs(format!("{} has no lock file: {e}", dir.display())))?;
    let ours = lock.lines().any(|l| l.starts_with("app=wavcraft"))
        && !machine.is_empty()
        && lock.lines().any(|l| l.strip_prefix("machine=") == Some(machine.as_str()));
    if !ours {
        return Err(RecoverError::NotOurs(format!("{} was not made by WavCraft on this machine", dir.display())));
    }
    let held = OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join(HELD_FILE))
        .map_err(|e| RecoverError::NotOurs(format!("{} has no session.held: {e}", dir.display())))?;
    if let Err(e) = held.try_lock() {
        return Err(RecoverError::InUse(format!("{} is in use by a running program ({e})", dir.display())));
    }
    Ok(held)
}
