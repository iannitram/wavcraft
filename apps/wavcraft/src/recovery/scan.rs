use std::path::{Path, PathBuf};
use std::sync::mpsc::{TryRecvError, channel};
use std::time::Duration;

use wavcraft_core::autosave::{Recoverable, recoverable_sessions};
use wavcraft_core::take_recovery::unfinished_takes;

use super::Recovery;
use super::retry::Retry;

/// The default for how often a journal is handed to the writer (the Auto Save preference
/// overrides it). Edits in between are in the next one.
const INTERVAL: Duration = Duration::from_secs(wavcraft_core::settings::DEFAULT_INTERVAL_SECS);

impl Recovery {
    /// Look for recoverable sessions under `roots` on a worker thread, then sweep the stale
    /// sessions that hold no journal (a sweep never removes a recoverable one).
    /// `takes_dir`: the folder takes are recorded in, searched for unfinished takes.
    pub fn new(roots: Vec<PathBuf>, takes_dir: Option<PathBuf>, wake: impl Fn() + Send + 'static) -> Recovery {
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new().name("recovery scan".into()).spawn(move || {
            let found: Vec<Recoverable> = roots.iter().flat_map(|r| recoverable_sessions(r)).collect();
            let takes = takes_dir.map(|d| unfinished_takes(&d)).unwrap_or_default();
            let _ = tx.send((found, takes));
            wake();
            // Then, in this same thread, the sweep of sessions with nothing to recover: two probes
            // of one session's lock at once would each see the other's as a running program.
            for root in &roots {
                wavcraft_core::store::sweep_stale_sessions(Some(root));
            }
        });
        Recovery {
            offers: Vec::new(),
            takes: Vec::new(),
            scanned: spawned.is_err(),
            scan: spawned.ok().map(|_| rx),
            dismissed: false,
            confirming: None,
            confirming_take: None,
            saver: None,
            last_sig: None,
            last_file: None,
            last_offer: None,
            retry: Retry::default(),
            refiles: Vec::new(),
            reports: Vec::new(),
            enabled: true,
            interval: INTERVAL,
        }
    }

    /// Take the scan's answer when it arrives.
    pub fn poll(&mut self) {
        let Some(rx) = &self.scan else { return };
        match rx.try_recv() {
            Ok((found, takes)) => {
                if !takes.is_empty() {
                    log::info!(target: "wavcraft", "recovery: {} take(s) from a recording that ended without finishing can be recovered", takes.len());
                }
                self.takes = takes;
                if !found.is_empty() {
                    log::info!(target: "wavcraft", "recovery: {} session(s) from a run that ended without closing can be recovered", found.len());
                }
                self.offers = found;
                self.scanned = true;
                self.scan = None;
            }
            Err(TryRecvError::Disconnected) => {
                self.scanned = true;
                self.scan = None;
            }
            Err(TryRecvError::Empty) => {}
        }
    }
}

/// The folders to look in for sessions left behind: the chosen session folder, the default, and
/// the old default (`<system cache dir>/wavcraft/sessions`, where the default lived before S5.6,
/// #1698, moved it to the local app data folder), so a session a pre-move run left in the old
/// location is still offered for recovery. Each folder once.
pub fn roots(chosen: &Path, default: &Path) -> Vec<PathBuf> {
    let mut v = vec![chosen.to_path_buf(), default.to_path_buf()];
    if let Some(old) = dirs::cache_dir() {
        v.push(old.join("wavcraft").join("sessions"));
    }
    let mut out: Vec<PathBuf> = Vec::with_capacity(v.len());
    for p in v {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}
