use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use super::codec::{Parsed, ParsedStep, decode};
use super::{Extra, JOURNAL_FILE};
use crate::doc::history::History;
use crate::doc::{Channel, DocState, Piece, SourceFormat};
use crate::markers::{Marker, Markers};
use crate::store::{BlockHandle, HELD_FILE, LOCK_FILE, Store, StoreOptions, machine_id, stale_candidates};

/// What a journal says about its document.
#[derive(Debug, Clone, PartialEq)]
pub struct JournalInfo {
    pub labels: Vec<String>,
    pub cursor: usize,
    pub frames: u64,
    pub channels: usize,
    pub sample_rate: u32,
    pub source_path: PathBuf,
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

fn info_of(p: &Parsed) -> JournalInfo {
    let frames = p
        .steps
        .get(p.cursor)
        .and_then(|s| s.chans.first())
        .and_then(|c| p.chans.get(*c))
        .map_or(0, |c| c.iter().map(|x| u64::from(x.2)).sum::<u64>());
    let channels = p.steps.get(p.cursor).map_or(0, |s| s.chans.len());
    JournalInfo {
        labels: p.steps.iter().map(|s| s.label.clone()).collect(),
        cursor: p.cursor,
        frames,
        channels,
        sample_rate: p.steps.get(p.cursor).map_or(0, |s| s.rate),
        source_path: p.steps.get(p.cursor).and_then(|s| p.sources.get(s.source)).map(|s| s.path.clone()).unwrap_or_default(),
    }
}

/// The stale sessions under `root` that hold a journal: recovery candidates, newest first. Never
/// a running program's session.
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
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RecoverError::InUse(s) | RecoverError::NotOurs(s) | RecoverError::Journal(s) => f.write_str(s),
            RecoverError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RecoverError {}

impl From<io::Error> for RecoverError {
    fn from(e: io::Error) -> Self {
        RecoverError::Io(e)
    }
}

/// A session brought back: its store (now owned by this run), and the history's steps.
pub struct Recovered {
    pub store: Store,
    /// Label and state, oldest first.
    pub steps: Vec<(String, DocState)>,
    pub cursor: usize,
    /// Each step's [`Extra`] records, parallel to `steps`: for the app to put back beside the
    /// restored states (markers and the like), including records of keys it does not know.
    pub extras: Vec<Vec<Extra>>,
}

impl Recovered {
    /// The undo history, with the cursor where it was. `None` only for an empty recovery (never
    /// made by [`recover`]).
    pub fn into_history(self, cap_disk_bytes: u64) -> Option<History> {
        History::restore(self.steps, self.cursor, cap_disk_bytes)
    }
}

/// Take over the stale session folder `dir` and rebuild its document and undo history from its
/// journal. See the module notes for the rules; on any error the folder is untouched.
pub fn recover(dir: &Path, opts: StoreOptions) -> Result<Recovered, RecoverError> {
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
    let text = std::fs::read_to_string(dir.join(JOURNAL_FILE))
        .map_err(|e| RecoverError::Journal(format!("no readable journal in {}: {e}", dir.display())))?;
    let parsed = decode(&text).map_err(|e| RecoverError::Journal(format!("the journal in {}: {e}", dir.display())))?;
    let store = Store::adopt(dir, held, opts, parsed.next_id)?;
    let bad = |e: String| RecoverError::Journal(format!("the journal in {}: {e}", dir.display()));
    let mut handles: HashMap<u64, Arc<BlockHandle>> = HashMap::new();
    for b in &parsed.blocks {
        let h = store.adopt_block(*b).map_err(|e| bad(e.to_string()))?;
        if handles.insert(b.id.0, h).is_some() {
            return Err(bad(format!("block {} listed twice", b.id.0)));
        }
    }
    let mut channels: Vec<Arc<Channel>> = Vec::with_capacity(parsed.chans.len());
    for pieces in &parsed.chans {
        let mut ch = Channel::new();
        for &(id, offset, len) in pieces {
            let block = if id == 0 {
                Store::zero()
            } else {
                handles.get(&id).cloned().ok_or_else(|| bad(format!("a piece names block {id}, which is not listed")))?
            };
            ch.push(Piece::new(block, offset, len).ok_or_else(|| bad(format!("a piece of block {id} runs past the block")))?);
        }
        channels.push(Arc::new(ch));
    }
    let sources: Vec<Arc<SourceFormat>> = parsed.sources.into_iter().map(Arc::new).collect();
    let mut extras: Vec<Vec<Extra>> = vec![Vec::new(); parsed.steps.len()];
    for (i, x) in parsed.extras {
        extras[i].push(x);
    }
    let mut marks: HashMap<usize, Vec<Marker>> = HashMap::new();
    for (i, m) in parsed.mark_items {
        marks.entry(i).or_default().push(m);
    }
    let next_ids: HashMap<usize, u64> = parsed.marks.into_iter().collect();
    let mut steps = Vec::with_capacity(parsed.steps.len());
    for (i, ParsedStep { label, rate, source, chans }) in parsed.steps.into_iter().enumerate() {
        let chs = chans
            .iter()
            .map(|i| channels.get(*i).cloned().ok_or_else(|| bad("a step names a channel that is not there".to_string())))
            .collect::<Result<Vec<_>, _>>()?;
        let mut state = DocState::from_shared(store.clone(), chs, rate, sources[source].clone()).map_err(|e| bad(e.to_string()))?;
        let list = marks.remove(&i);
        if list.is_some() || next_ids.contains_key(&i) {
            let next_id = next_ids.get(&i).copied().unwrap_or(0);
            state = state.with_markers(Arc::new(Markers::from_raw(list.unwrap_or_default(), next_id)));
        }
        steps.push((label, state));
    }
    store.thaw();
    Ok(Recovered { store, steps, cursor: parsed.cursor, extras })
}

/// Remove a stale session folder the owner chose to discard (its recovery declined). Refuses a
/// folder a running program holds, or one this machine did not make. This is the only thing
/// that removes a session with a journal.
pub fn discard(dir: &Path) -> Result<(), RecoverError> {
    let machine = machine_id();
    let lock = std::fs::read_to_string(dir.join(LOCK_FILE)).map_err(|e| RecoverError::NotOurs(format!("{} has no lock file: {e}", dir.display())))?;
    if machine.is_empty()
        || !lock.lines().any(|l| l.strip_prefix("machine=") == Some(machine.as_str()))
        || !lock.lines().any(|l| l.starts_with("app=wavcraft"))
    {
        return Err(RecoverError::NotOurs(format!("{} was not made by WavCraft on this machine", dir.display())));
    }
    let held = OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join(HELD_FILE))
        .map_err(|e| RecoverError::NotOurs(format!("{} has no session.held: {e}", dir.display())))?;
    held.try_lock().map_err(|e| RecoverError::InUse(format!("{} is in use by a running program ({e})", dir.display())))?;
    drop(held);
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
