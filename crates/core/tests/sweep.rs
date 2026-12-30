//! Stale session folders (2026-10-19, the Mac test machine): a run ended by a signal or a crash left its
//! session store behind (measured: 3 runs, 3 folders, 66 MB for a 1-minute file), and nothing
//! removed it. `sweep_stale_sessions` removes those, and only those.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use wavcraft_core::autosave::{JOURNAL_FILE, JOURNAL_TMP};
use wavcraft_core::store::{HELD_FILE, LOCK_FILE, Store, StoreOptions, has_journal, machine_id, stale_sessions, sweep_stale_sessions, this_host};

#[path = "sweep/journal_and_root.rs"]
mod journal_and_root;
#[path = "sweep/stale_and_locks.rs"]
mod stale_and_locks;

/// A folder in the system's temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a unique empty directory under the system temp folder.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-sweep-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary directory and its contents.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A pid no process has: above every platform's pid range.
const DEAD_PID: u32 = 4_000_000_000;

/// A session-shaped folder with a lock file and some bytes in a pack.
fn session(root: &Path, name: &str, lock: Option<&str>) -> PathBuf {
    let dir = root.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    if let Some(lock) = lock {
        std::fs::write(dir.join(LOCK_FILE), lock).unwrap();
        std::fs::write(dir.join(HELD_FILE), b"").unwrap();
    }
    std::fs::write(dir.join("pack-0001.f32"), vec![0u8; 4096]).unwrap();
    dir
}

/// A session folder from before `session.held`.
fn session_without_held(root: &Path, name: &str, lock: &str) -> PathBuf {
    let dir = session(root, name, Some(lock));
    std::fs::remove_file(dir.join(HELD_FILE)).unwrap();
    dir
}

/// The lock file of a session left by a dead run on this machine.
fn dead_lock() -> String {
    format!("pid={DEAD_PID}\nhost={}\nmachine={}\napp=wavcraft 0.1.0\n", this_host(), machine_id())
}
