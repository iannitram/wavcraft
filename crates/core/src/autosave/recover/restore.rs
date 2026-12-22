use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use super::super::codec::{Parsed, ParsedStep, apply_state, decode};
use super::super::{Extra, JOURNAL_FILE};
use super::error::{RecoverError, lock_owned_session};
use crate::doc::history::History;
use crate::doc::{Channel, DocState, Piece, SourceFormat};
use crate::markers::{Marker, Markers};
use crate::store::{BlockHandle, Store, StoreOptions};

/// A session brought back: its store (now owned by this run), and the history's steps.
pub struct Recovered {
    pub store: Store,
    /// Label and state, oldest first.
    pub steps: Vec<(String, DocState)>,
    pub cursor: usize,
    /// Each step's [`Extra`] records, parallel to `steps`: for the app to put back beside the
    /// restored states (markers and the like), including records of keys it does not know.
    pub extras: Vec<Vec<Extra>>,
    /// What the journal held but could not be restored, in words for the user (empty: all of it).
    pub incomplete: Vec<&'static str>,
}

impl Recovered {
    /// Converts the recovered steps into an undo [`History`] with the cursor where it was.
    /// Returns `None` only for an empty recovery (never produced by [`recover`]).
    pub fn into_history(self, cap_disk_bytes: u64) -> Option<History> {
        History::restore(self.steps, self.cursor, cap_disk_bytes)
    }
}

/// Adopts every block and builds shared channel piece tables referenced by `parsed`.
/// Rejects duplicate block IDs, dangling block references, or pieces that run past a block's end.
fn adopt_channels(dir: &Path, store: &Store, parsed: &Parsed) -> Result<Vec<Arc<Channel>>, RecoverError> {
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
    Ok(channels)
}

/// Takes over the stale session folder `dir` and rebuilds its document and undo history from its
/// journal. On any error the folder is left untouched.
pub fn recover(dir: &Path, opts: StoreOptions) -> Result<Recovered, RecoverError> {
    let held = lock_owned_session(dir)?;
    let text = std::fs::read_to_string(dir.join(JOURNAL_FILE))
        .map_err(|e| RecoverError::Journal(format!("no readable journal in {}: {e}", dir.display())))?;
    let parsed = decode(&text).map_err(|e| RecoverError::Journal(format!("the journal in {}: {e}", dir.display())))?;
    let store = Store::adopt(dir, held, opts, parsed.next_id)?;
    let bad = |e: String| RecoverError::Journal(format!("the journal in {}: {e}", dir.display()));
    let channels = adopt_channels(dir, &store, &parsed)?;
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
            .map(|idx| channels.get(*idx).cloned().ok_or_else(|| bad("a step names a channel that is not there".to_string())))
            .collect::<Result<Vec<_>, _>>()?;
        let mut state = DocState::from_shared(store.clone(), chs, rate, sources[source].clone()).map_err(|e| bad(e.to_string()))?;
        let list = marks.remove(&i);
        if list.is_some() || next_ids.contains_key(&i) {
            let next_id = next_ids.get(&i).copied().unwrap_or(0);
            state = state.with_markers(Arc::new(Markers::from_raw(list.unwrap_or_default(), next_id)));
        }
        steps.push((label, state));
    }
    let incomplete = apply_state(&mut steps, &mut extras, parsed.cursor);
    store.thaw();
    Ok(Recovered { store, steps, cursor: parsed.cursor, extras, incomplete })
}

/// Removes a stale session folder the owner chose to discard. Refuses a folder held by a running
/// program or not created by WavCraft on this machine.
pub fn discard(dir: &Path) -> Result<(), RecoverError> {
    let held = lock_owned_session(dir)?;
    drop(held);
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
