//! Streaming block-by-block channel mix, parallel resampling, and store writer.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;

use crate::convert::resampler::{Resampler, Table};
use crate::convert::settings::Quality;
use crate::doc::edit::EditError;
use crate::doc::{Channel, DocState, Piece};
use crate::store::{BLOCK_FRAMES, Store};

use super::Plan;

/// Appends samples to a channel as whole blocks of the store.
struct Writer {
    pending: Vec<f32>,
    channel: Channel,
}

impl Writer {
    /// Create an empty streaming block writer.
    fn new() -> Writer {
        Writer { pending: Vec::with_capacity(BLOCK_FRAMES * 2), channel: Channel::new() }
    }

    /// Flush full `BLOCK_FRAMES` chunks to `store`, or any remaining samples when `all` is true.
    fn flush(&mut self, store: &Store, all: bool) -> io::Result<()> {
        while self.pending.len() >= BLOCK_FRAMES || (all && !self.pending.is_empty()) {
            let n = self.pending.len().min(BLOCK_FRAMES);
            let block = store.append(&self.pending[..n])?;
            if let Some(p) = Piece::whole(block) {
                self.channel.push(p);
            }
            self.pending.drain(..n);
        }
        Ok(())
    }
}

/// Read `doc` block by block, mix to the plan's working channels, resample, write.
pub(super) fn stream(
    doc: &DocState,
    plan: &Plan,
    resample: Option<(u32, u32, Quality)>,
    out_len: u64,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64),
) -> Result<Vec<Arc<Channel>>, EditError> {
    let (src, work) = (doc.channel_count(), plan.rows.len());
    let in_len = doc.len_frames();
    let table = resample.map(|(i, o, q)| Arc::new(Table::new(u64::from(i), u64::from(o), q)));
    let mut resamplers: Vec<Option<Resampler>> = (0..work)
        .map(|_| resample.zip(table.as_ref()).map(|((i, o, _), t)| Resampler::new(t.clone(), u64::from(i), u64::from(o), in_len, out_len)))
        .collect();
    let mut writers: Vec<Writer> = (0..work).map(|_| Writer::new()).collect();
    let mut input: Vec<Vec<f32>> = vec![vec![0.0; BLOCK_FRAMES]; src];
    let mut mixed: Vec<Vec<f32>> = vec![Vec::new(); work];
    let mut at = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(EditError::Cancelled);
        }
        let n = (in_len - at).min(BLOCK_FRAMES as u64) as usize;
        for (ch, buf) in input.iter_mut().enumerate() {
            let got = doc.read(ch, at, &mut buf[..n])?;
            if got != n {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length").into());
            }
        }
        let last = at + n as u64 >= in_len;
        // Mix. A plain copy when a row is one source channel at full weight.
        for (row, out) in plan.rows.iter().zip(mixed.iter_mut()) {
            out.clear();
            out.resize(n, 0.0);
            for (j, &w) in row.iter().enumerate() {
                if w == 0.0 {
                    continue;
                }
                for (o, x) in out.iter_mut().zip(&input[j][..n]) {
                    *o += w * x;
                }
            }
        }
        // Resample (in parallel per channel) into each writer's pending samples.
        mixed.par_iter().zip(resamplers.par_iter_mut()).zip(writers.par_iter_mut()).for_each(|((m, rs), w)| match rs {
            Some(r) => r.process(m, last, &mut w.pending),
            None => w.pending.extend_from_slice(m),
        });
        for w in &mut writers {
            w.flush(doc.store(), false)?;
        }
        at += n as u64;
        progress(if in_len == 0 { 1.0 } else { (at as f64 / in_len as f64).min(1.0) * 0.99 });
        if last {
            break;
        }
    }
    let mut out = Vec::with_capacity(work);
    for mut w in writers {
        w.flush(doc.store(), true)?;
        out.push(Arc::new(w.channel));
    }
    Ok(out)
}
