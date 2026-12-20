//! Clip channel mapping and cross-store block import.

use std::io;
use std::sync::Arc;

use crate::doc::{Channel, Piece};
use crate::store::{BLOCK_FRAMES, Store};

use super::super::types::{Clip, EditError};

/// The clip channel each of the document channels in `active` gets, as `(channel, source)`:
/// channel to channel for equal counts, the one channel of a mono clip to each, or the clip's
/// channels mixed to their mean for a mono document. A clip from another store is copied in
/// (only the channels used; a mono clip once).
pub(in crate::doc::edit) fn paste_sources(store: &Store, clip: &Clip, n: usize, active: &[usize]) -> Result<Vec<(usize, Arc<Channel>)>, EditError> {
    let k = clip.channels.len();
    let foreign = !store.same_store(&clip.store);
    let bring =
        |c: &Arc<Channel>| -> io::Result<Arc<Channel>> { if foreign { Ok(Arc::new(import(store, &clip.store, &[c])?)) } else { Ok(c.clone()) } };
    if k == n {
        let mut out = Vec::with_capacity(active.len());
        for &c in active {
            if let Some(src) = clip.channels.get(c) {
                out.push((c, bring(src)?));
            }
        }
        Ok(out)
    } else if k == 1 {
        let Some(first) = clip.channels.first() else { return Ok(Vec::new()) };
        let src = bring(first)?;
        Ok(active.iter().map(|&c| (c, src.clone())).collect())
    } else if n == 1 {
        let all: Vec<&Arc<Channel>> = clip.channels.iter().collect();
        let mixed = Arc::new(import(store, &clip.store, &all)?);
        Ok(active.iter().map(|&c| (c, mixed.clone())).collect())
    } else {
        Err(EditError::Channels { clip: k, doc: n })
    }
}

/// Copy channels of a clip (from `from`) into `store` as new blocks; several channels are mixed
/// to their mean.
fn import(store: &Store, from: &Store, chans: &[&Arc<Channel>]) -> io::Result<Channel> {
    let len = chans.first().map_or(0, |c| c.len());
    let mut acc = vec![0.0f32; BLOCK_FRAMES];
    let mut buf = vec![0.0f32; BLOCK_FRAMES];
    let mut out = Channel::new();
    let mut at = 0u64;
    let scale = 1.0 / chans.len().max(1) as f32;
    while at < len {
        let m = (len - at).min(BLOCK_FRAMES as u64) as usize;
        let acc = &mut acc[..m];
        for (k, ch) in chans.iter().enumerate() {
            let dst = if k == 0 { &mut *acc } else { &mut buf[..m] };
            if ch.read(from, at, dst)? != m {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "clip shorter than its length"));
            }
            if k > 0 {
                for (a, b) in acc.iter_mut().zip(&buf[..m]) {
                    *a += *b;
                }
            }
        }
        if chans.len() > 1 {
            for a in acc.iter_mut() {
                *a *= scale;
            }
        }
        if let Some(p) = Piece::whole(store.append(acc)?) {
            out.push(p);
        }
        at += m as u64;
    }
    Ok(out)
}
