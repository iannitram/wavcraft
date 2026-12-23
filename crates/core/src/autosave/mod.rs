//! Auto Save and crash recovery (roadmap A239).
//!
//! The session store already keeps every sample on disk in append-only packs; what a crash loses
//! is the *piece table* and the *undo history* that say which parts of which blocks make the
//! document. This module writes them to a **journal** (`journal.wcj`) in the session folder and
//! reads them back after a crash.
//!
//! **Writing** ([`write_journal`]; [`Autosaver`] does it on a worker thread, newest snapshot
//! only):
//! 1. [`Store::sync`] makes every block the journal will name durable (flush, fsync);
//! 2. the journal is written to `journal.wcj.tmp` (owner-only on Unix), fsynced, renamed over
//!    `journal.wcj`, and the folder fsynced. So the journal on disk is always a complete one
//!    that names only durable blocks; a crash mid-write leaves the previous one.
//! 3. The [`Autosaver`] **pins** the blocks of the journal last made durable (it holds their
//!    handles), so the store cannot delete a pack the journal on disk still needs, even after the
//!    history has dropped those steps and before the next journal is durable.
//!
//! **Reading** ([`recoverable_sessions`], [`recover`]): a stale session folder (its program is
//! gone: [`crate::store::stale_sessions`]'s checks) that holds a journal is *recoverable*. The
//! stale-session sweep never removes such a folder, damaged journal or not; only
//! [`discard`], which the owner asks for, does. [`recover`] takes the folder's lock (a running
//! program's session is refused), adopts the packs, checks every block against its pack, and
//! rebuilds the states and labels. If anything fails, every file is left as found.
//!
//! Each history step is recorded with **its own** document state: its sample rate and its source
//! (so an older step restored by undo has the rate and source it had), and any number of
//! [`Extra`] records, opaque versioned text per step that features keeping data beside the
//! samples give through [`Snapshot::with_extras`] and read back from
//! [`Recovered::extras`]. Unknown keys and versions are carried, never dropped.
//!
//! Metadata, marker colours and descriptions and the transcript are records of the same kind, made
//! by the journal itself and put back onto the states by [`recover`] (`codec/state`).
//!
//! The journal is plain text (see `encode`), versioned, with an FNV-1a checksum of everything
//! before its last line, so a damaged one is refused rather than half-read.

mod codec;
mod file;
mod recover;
mod writer;

pub use codec::{fnv1a, seal, unseal};
pub use file::DocFile;
pub use recover::{JournalInfo, RecoverError, Recoverable, Recovered, discard, recover, recoverable_sessions};
pub use writer::{AutosaveStats, Autosaver, write_journal};

use std::sync::Arc;

use crate::doc::DocState;
use crate::doc::history::History;
#[cfg(doc)]
use crate::store::Store;

/// The journal in a session folder.
pub const JOURNAL_FILE: &str = "journal.wcj";
/// Where a journal is written before it is renamed over [`JOURNAL_FILE`]. A crash between the
/// two can leave this file behind.
pub const JOURNAL_TMP: &str = "journal.wcj.tmp";

/// A piece of per-step document state the core does not know the shape of (markers, a selection,
/// anything a later feature keeps beside the samples), carried through the journal as opaque
/// versioned text so recovery gives it back with the step it belonged to. The owner of `key`
/// defines `data` and bumps `version` when its meaning changes; a reader that does not know a
/// key or version keeps the record and does not interpret it (so nothing is ever dropped).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extra {
    /// Who owns the record, e.g. `markers`. Not empty.
    pub key: String,
    /// The owner's format version for `data`.
    pub version: u32,
    /// The owner's text (any characters).
    pub data: String,
}

/// What a journal records: the history's steps (label and state, oldest first) and the cursor.
/// Each state's own sample rate and source are recorded with its step, and so is its `extras`.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub steps: Vec<(String, Arc<DocState>)>,
    pub cursor: usize,
    /// Per-step [`Extra`] records, parallel to `steps` (a missing entry is none).
    pub extras: Vec<Vec<Extra>>,
}

impl Snapshot {
    /// The history as it is now (cheap: clones `Arc`s).
    pub fn of(history: &History) -> Snapshot {
        Snapshot {
            steps: history.steps().iter().map(|s| (s.label().to_string(), s.state().clone())).collect(),
            cursor: history.cursor(),
            extras: Vec::new(),
        }
    }

    /// The same snapshot with `f(step index, state)` giving each step's extra records (what the
    /// app keeps per state beside the samples, such as markers).
    pub fn with_extras(mut self, mut f: impl FnMut(usize, &DocState) -> Vec<Extra>) -> Snapshot {
        self.extras = self.steps.iter().enumerate().map(|(i, (_, st))| f(i, st)).collect();
        self
    }

    /// A token that changes when the history changes (a step added, dropped or replaced, the
    /// cursor moved): the app compares it to know whether to offer a new snapshot.
    pub fn signature(history: &History) -> (usize, usize, usize, usize, usize) {
        let ptr = |s: Option<&crate::doc::history::Step>| s.map_or(0, |s| Arc::as_ptr(s.state()) as usize);
        (history.steps().len(), history.cursor(), history.dropped_total(), ptr(history.steps().first()), ptr(history.steps().last()))
    }
}
