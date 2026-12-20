//! Window › Sample Statistics: the scan runs on a worker thread (streamed from the document,
//! never the whole file in memory) and the panel shows the numbers per channel. The maths is in
//! `wavcraft_core::stats`.

mod job;
mod ui;

use std::sync::Arc;

use wavcraft_core::DocState;
use wavcraft_core::stats::Stats;

/// What a button in the panel asks the window to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Peak,
    NextClip,
    PrevClip,
}

/// The last result, with the document step it measured.
pub struct Measured {
    pub state: Arc<DocState>,
    pub stats: Stats,
    pub whole: bool,
}

#[derive(Default)]
pub struct StatsPanel {
    pub show: bool,
    job: Option<job::Job>,
    pub measured: Option<Measured>,
    pub error: Option<String>,
}
