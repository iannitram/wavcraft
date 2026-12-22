use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::super::JOURNAL_FILE;
use super::super::codec::{Parsed, decode};
use super::super::file::path_in;
use crate::store::stale_candidates;

/// What a journal says about its document.
#[derive(Debug, Clone, PartialEq)]
pub struct JournalInfo {
    pub labels: Vec<String>,
    pub cursor: usize,
    pub frames: u64,
    pub channels: usize,
    pub sample_rate: u32,
    /// The document's file: the one last saved to, or for an older journal the one opened.
    pub path: PathBuf,
}

/// A stale session folder that holds a journal.
#[derive(Debug, Clone)]
pub struct Recoverable {
    pub dir: PathBuf,
    pub bytes: u64,
    /// When the journal was last written.
    pub saved_at: Option<SystemTime>,
    /// What the journal says, or why it cannot be read (then the folder is kept, not recovered).
    pub info: Result<JournalInfo, String>,
}

/// Summarizes the step at `p.cursor` into a [`JournalInfo`], defaulting missing fields to zero or empty.
pub(super) fn info_of(p: &Parsed) -> JournalInfo {
    let frames = p
        .steps
        .get(p.cursor)
        .and_then(|s| s.chans.first())
        .and_then(|c| p.chans.get(*c))
        .map_or(0, |c| c.iter().map(|x| u64::from(x.2)).sum::<u64>());
    let recorded = path_in(p.extras.iter().filter(|(i, _)| *i == p.cursor).map(|(_, x)| x));
    let channels = p.steps.get(p.cursor).map_or(0, |s| s.chans.len());
    JournalInfo {
        labels: p.steps.iter().map(|s| s.label.clone()).collect(),
        cursor: p.cursor,
        frames,
        channels,
        sample_rate: p.steps.get(p.cursor).map_or(0, |s| s.rate),
        path: recorded.or_else(|| p.steps.get(p.cursor).and_then(|s| p.sources.get(s.source)).map(|s| s.path.clone())).unwrap_or_default(),
    }
}

/// Lists stale sessions under `root` that hold a journal, newest first. Never includes a running program's session.
pub fn recoverable_sessions(root: &Path) -> Vec<Recoverable> {
    let mut out: Vec<Recoverable> = stale_candidates(root)
        .into_iter()
        .filter(|(_, journaled)| *journaled)
        .map(|(s, _)| {
            let saved_at = std::fs::metadata(s.dir.join(JOURNAL_FILE)).and_then(|m| m.modified()).ok();
            let info = std::fs::read_to_string(s.dir.join(JOURNAL_FILE))
                .map_err(|e| format!("the journal cannot be read: {e}"))
                .and_then(|t| decode(&t))
                .map(|p| info_of(&p));
            Recoverable { dir: s.dir, bytes: s.bytes, saved_at, info }
        })
        .collect();
    out.sort_by_key(|r| std::cmp::Reverse(r.saved_at));
    out
}
