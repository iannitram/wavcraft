//! Auto Save and crash recovery in the window (A239): keeps the session's journal current while
//! the owner edits, and, at start-up, offers to recover the work of a run that ended without
//! closing its session. The journal, the recovery and the safety rules are in
//! `wavcraft_core::autosave`; this module only drives them.

mod line;
mod refile;
mod retry;
mod scan;
mod track;
mod ui;

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use wavcraft_core::autosave::{Autosaver, Recoverable};
use wavcraft_core::save::KeptType;
use wavcraft_core::take_recovery::UnfinishedTake;

pub use retry::Report;
pub use scan::roots;

/// What the owner chose in the recovery window.
pub enum Choice {
    Recover(usize),
    Discard(usize),
    /// Repair and open an unfinished take (C032).
    RecoverTake(usize),
    /// Delete an unfinished take, after the second confirmation.
    DiscardTake(usize),
}

pub struct Recovery {
    /// Sessions a crashed run left that hold a journal (found once, at start-up).
    pub offers: Vec<Recoverable>,
    /// The scan at start-up is done.
    pub scanned: bool,
    /// Takes a crashed recording left, found with the sessions (C032). Never deleted by a scan.
    pub takes: Vec<UnfinishedTake>,
    scan: Option<Receiver<(Vec<Recoverable>, Vec<UnfinishedTake>)>>,
    /// The window was closed with "Later".
    dismissed: bool,
    /// The offer being asked "discard for good?".
    confirming: Option<usize>,
    /// The take being asked "delete for good?".
    confirming_take: Option<usize>,
    /// The open document's journal writer, and which session folder it is for.
    saver: Option<(PathBuf, Autosaver)>,
    last_sig: Option<(usize, usize, usize, usize, usize)>,
    /// The document's file as the journal has it.
    last_file: Option<(PathBuf, Option<KeptType>)>,
    last_offer: Option<Instant>,
    /// Failed writes: what to report and when to try again.
    retry: retry::Retry,
    /// Journals of documents saved while not current, not yet written.
    refiles: Vec<refile::Refile>,
    /// What those have to say in the status line.
    reports: Vec<Report>,
    /// Auto Save preferences: on or off, and the most often a journal is handed over.
    enabled: bool,
    interval: Duration,
}
