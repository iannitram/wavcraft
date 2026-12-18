use std::fmt;
use std::sync::Arc;

use super::super::DocState;
use super::super::edit::Change;
use crate::markers::Shift;
use crate::space::format_bytes;

/// The largest default disk cap: 100 GB.
pub const MAX_DEFAULT_CAP: u64 = 100_000_000_000;
/// A job may not leave less than this free on the session folder's disk: 2 GB.
pub const FREE_RESERVE: u64 = 2_000_000_000;
/// The first step's label.
pub const OPEN: &str = "Open";

/// Monotonic identifier for a [`Step`] within one [`History`](super::History). Never reused after
/// eviction or rollback, so anchors remain valid even when earlier steps are dropped by the disk
/// cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StepId(pub(super) u64);

/// A saved rollback/squash anchor captured before a multi-step script runs (N4.9). Holds an
/// `Arc` to the pre-script [`DocState`] so rollback succeeds even if the disk cap evicted the
/// anchored step mid-script.
#[derive(Debug, Clone)]
pub struct Anchor {
    pub(super) id: StepId,
    pub(super) next_id: u64,
    pub(super) label: String,
    pub(super) state: Arc<DocState>,
    pub(super) change: Change,
}

impl Anchor {
    pub fn id(&self) -> StepId {
        self.id
    }

    pub fn state(&self) -> &Arc<DocState> {
        &self.state
    }
}

/// One state in the history.
#[derive(Debug, Clone)]
pub struct Step {
    pub(super) id: StepId,
    pub(super) label: String,
    pub(super) state: Arc<DocState>,
    /// Bytes of blocks this step brought into the history (new audio it made).
    pub(super) made_bytes: u64,
    /// What the step changed from the one before it (for the views, task 05).
    pub(super) change: Change,
    /// The audio-position shifts this step applied, in order (a compound edit may apply several).
    /// Empty when the edit did not move time.
    pub(super) shifts: Vec<Shift>,
    /// Whether `shifts` accounts for every move of audio this step made. False when the length
    /// may have changed with no shift recorded (a plain [`History::push`](super::History::push),
    /// a restored journal), or when the step stands for steps that are partly unknown or gone.
    pub(super) shifts_known: bool,
}

impl Step {
    pub fn id(&self) -> StepId {
        self.id
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn state(&self) -> &Arc<DocState> {
        &self.state
    }

    pub fn made_bytes(&self) -> u64 {
        self.made_bytes
    }

    pub fn change(&self) -> &Change {
        &self.change
    }

    /// The single shift this step applied, or `None` when it applied none or several.
    pub fn shift(&self) -> Option<&Shift> {
        match self.shifts.as_slice() {
            [one] => Some(one),
            _ => None,
        }
    }

    /// Every shift this step applied, in order.
    pub fn shifts(&self) -> &[Shift] {
        &self.shifts
    }
}

/// A job would leave too little disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoSpace {
    pub needed: u64,
    pub free: u64,
}

impl fmt::Display for NoSpace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "needs {}, {} free (WavCraft keeps {} free on the session folder's disk)",
            format_bytes(self.needed),
            format_bytes(self.free),
            format_bytes(FREE_RESERVE)
        )
    }
}

impl std::error::Error for NoSpace {}
