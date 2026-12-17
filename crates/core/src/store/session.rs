//! Session folder discovery, lock identity, and stale-session sweeping.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

#[cfg(doc)]
use super::Store;
use super::{HELD_FILE, LOCK_FILE};

/// A session folder this sweep may remove: named as [`Store::create_session`] names them (16 hex
/// digits), holding WavCraft's [`LOCK_FILE`] whose program is no longer running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleSession {
    pub dir: PathBuf,
    pub pid: u32,
    pub bytes: u64,
}

/// This machine's name, as session lock files record it (empty when the system won't say).
pub fn this_host() -> String {
    sysinfo::System::host_name().unwrap_or_default()
}

/// This machine's id for session locks: 32 random hex digits made once and kept in the local
/// (not roaming) data folder, `wavcraft/machine-id`. Two machines can share a hostname, never
/// this (Codex review CX-W3). Empty when it can't be read or made: then nothing is swept.
pub fn machine_id() -> String {
    static ID: LazyLock<String> = LazyLock::new(|| {
        let Some(dir) = dirs::data_local_dir().map(|d| d.join("wavcraft")) else { return String::new() };
        let path = dir.join("machine-id");
        let valid = |s: &str| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit());
        if let Ok(s) = std::fs::read_to_string(&path)
            && valid(s.trim())
        {
            return s.trim().to_string();
        }
        let Ok(id) = crate::random::hex(16) else { return String::new() };
        let made = std::fs::create_dir_all(&dir).and_then(|()| {
            let mut f = OpenOptions::new().write(true).create_new(true).open(&path)?;
            f.write_all(id.as_bytes())
        });
        match made {
            Ok(()) => id,
            // Another run made it first: use theirs.
            Err(_) => std::fs::read_to_string(&path).ok().map(|s| s.trim().to_string()).filter(|s| valid(s)).unwrap_or_default(),
        }
    });
    ID.clone()
}

/// The stale session folders under `root`: a run that ended without closing its store (killed,
/// crashed, or quit by a signal) leaves its folder, about 1.3 GB per hour of stereo audio, and
/// nothing else ever removes it. A folder counts as stale only when all of these hold, and
/// anything uncertain stays (Codex review CX-W3, 2026-10-19):
/// - its name is a session id (16 hex digits) and it is a folder;
/// - its [`LOCK_FILE`] says `app=wavcraft` and `machine=` **this machine's id** ([`machine_id`]):
///   a folder on a shared disk may be another computer's, even one with the same hostname;
/// - its [`HELD_FILE`] exists and this sweep can take its operating-system lock: no running
///   program holds it, whatever its pid or its program's name. A session from before
///   `session.held` (no machine id either) is never swept;
/// - it holds no autosave journal ([`has_journal`]): a journaled session may hold work to
///   recover.
pub fn stale_sessions(root: &Path) -> Vec<StaleSession> {
    stale_candidates(root).into_iter().filter(|(_, journaled)| !journaled).map(|(s, _)| s).collect()
}

/// Every stale session folder under `root` (the checks of [`stale_sessions`]), and for each
/// whether it holds a journal, so it is not for sweeping but for recovery.
pub(crate) fn stale_candidates(root: &Path) -> Vec<(StaleSession, bool)> {
    let machine = machine_id();
    if machine.is_empty() {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(root) else { return Vec::new() };
    let mut out = Vec::new();
    for e in entries.flatten() {
        let dir = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if !(name.len() == 16 && name.bytes().all(|b| b.is_ascii_hexdigit()) && dir.is_dir()) {
            continue;
        }
        let Ok(lock) = std::fs::read_to_string(dir.join(LOCK_FILE)) else { continue };
        let ours = lock.lines().any(|l| l.starts_with("app=wavcraft")) && lock.lines().any(|l| l.strip_prefix("machine=") == Some(machine.as_str()));
        if !ours {
            continue;
        }
        let pid = lock.lines().find_map(|l| l.strip_prefix("pid=")).and_then(|p| p.trim().parse::<u32>().ok()).unwrap_or(0);
        let Ok(held) = OpenOptions::new().read(true).write(true).open(dir.join(HELD_FILE)) else { continue };
        if held.try_lock().is_err() {
            continue; // a running program holds it
        }
        drop(held);
        let bytes = std::fs::read_dir(&dir).map_or(0, |d| d.flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum());
        let journaled = has_journal(&dir);
        out.push((StaleSession { dir, pid, bytes }, journaled));
    }
    out
}

/// Whether the session folder `dir` holds an autosave journal ([`crate::autosave::JOURNAL_FILE`])
/// or the half-written one a crash may leave ([`crate::autosave::JOURNAL_TMP`]): then it may hold
/// work that can be recovered, and no sweep removes it.
pub fn has_journal(dir: &Path) -> bool {
    dir.join(crate::autosave::JOURNAL_FILE).exists() || dir.join(crate::autosave::JOURNAL_TMP).exists()
}

/// Remove the [`stale_sessions`] under `root` (the default session root when `None`), logging
/// each one once. Returns the bytes freed.
pub fn sweep_stale_sessions(root: Option<&Path>) -> u64 {
    let root = root.map_or_else(default_sessions_root, Path::to_path_buf);
    let mut freed = 0;
    for s in stale_sessions(&root) {
        // A journal may have appeared since the list was made: then it is not ours to remove.
        if has_journal(&s.dir) {
            continue;
        }
        match std::fs::remove_dir_all(&s.dir) {
            Ok(()) => {
                freed += s.bytes;
                log::warn!(
                    "decision: sessions: removed a session folder left by a run that ended without closing it (pid {}, its lock released): {} MB in {}",
                    s.pid,
                    s.bytes / 1_000_000,
                    s.dir.display()
                );
            }
            Err(e) => log::warn!("decision: sessions: could not remove the stale session folder {}: {e}", s.dir.display()),
        }
    }
    freed
}

/// Where session folders go by default: `<local app data dir>/wavcraft/sessions`, the persistent
/// app-local folder [`machine_id`] keeps its file in, so OS temp and cache cleaners cannot delete
/// live journals and block stores (S5.6, #1698). The temp folder is only the last resort, when
/// there is no app-data folder at all.
pub fn default_sessions_root() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("wavcraft").join("sessions")
}

/// The text of a lock file for this run.
pub(super) fn lock_text() -> String {
    format!("pid={}\nhost={}\nmachine={}\napp=wavcraft {}\n", std::process::id(), this_host(), machine_id(), env!("CARGO_PKG_VERSION"))
}

/// A folder name nobody else is likely to pick: time, process and a counter, mixed.
pub(super) fn session_id(counter: u64) -> String {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let mut z = nanos ^ (u64::from(std::process::id()) << 32) ^ counter.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    format!("{:016x}", z ^ (z >> 31))
}
