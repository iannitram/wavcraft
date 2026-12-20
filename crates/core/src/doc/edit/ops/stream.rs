//! Chunked streaming edits for effects and generators: [`replace_range`] and [`generate`].

use std::io;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::doc::edit::piece_build::{Seg, build, check_range, finish};
use crate::doc::edit::types::{Change, ChannelMask, Crossfades, Edit, EditError};
use crate::doc::{Channel, DocState, Piece};
use crate::markers::Shift;
use crate::store::BLOCK_FRAMES;

/// The general path effects use: new audio for `range` of `channels`, made chunk by chunk.
///
/// `producer(start, input, output)` is called for each chunk of at most [`BLOCK_FRAMES`] frames
/// in order: `start` is the chunk's first frame, `input` holds the original samples of each
/// channel in the mask (in channel order) and `output` the buffers to fill, all the chunk's
/// length. The same two sets of buffers are reused for every chunk, so a 3-hour effect never
/// holds more than these in RAM. Each output chunk is appended to the store as a new block per
/// channel; the rest of the document is shared. Same length in and out, `edge` crossfades inside
/// both ends of the range.
///
/// Checks `cancel` before each chunk: when set, returns [`EditError::Cancelled`], and the blocks
/// already written die with their pieces. A producer error stops the edit the same way.
pub fn replace_range<F>(
    doc: &DocState,
    range: Range<u64>,
    channels: ChannelMask,
    label: &str,
    xf: Crossfades,
    cancel: &AtomicBool,
    mut producer: F,
) -> Result<Edit, EditError>
where
    F: FnMut(u64, &[&[f32]], &mut [&mut [f32]]) -> io::Result<()>,
{
    check_range(doc, &range)?;
    let active = channels.active(doc.channel_count());
    if range.is_empty() || active.is_empty() {
        return Ok(Edit::noop(doc, label));
    }
    let store = doc.store();
    let k = active.len();
    let mut input: Vec<Vec<f32>> = vec![vec![0.0; BLOCK_FRAMES]; k];
    let mut output: Vec<Vec<f32>> = vec![vec![0.0; BLOCK_FRAMES]; k];
    let mut made: Vec<Channel> = vec![Channel::new(); k];
    let mut at = range.start;
    while at < range.end {
        if cancel.load(Ordering::Relaxed) {
            return Err(EditError::Cancelled);
        }
        let m = (range.end - at).min(BLOCK_FRAMES as u64) as usize;
        for (buf, &c) in input.iter_mut().zip(&active) {
            let got = doc.read(c, at, &mut buf[..m])?;
            if got != m {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length").into());
            }
        }
        {
            let ins: Vec<&[f32]> = input.iter().map(|b| &b[..m]).collect();
            let mut outs: Vec<&mut [f32]> = output.iter_mut().map(|b| &mut b[..m]).collect();
            producer(at, &ins, &mut outs)?;
        }
        for (buf, ch) in output.iter().zip(made.iter_mut()) {
            let block = store.append(&buf[..m])?;
            if let Some(p) = Piece::whole(block) {
                ch.push(p);
            }
        }
        at += m as u64;
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(EditError::Cancelled);
    }
    let len = doc.len_frames();
    let edge = Crossfades::frames(xf.edge, doc.sample_rate());
    let mut out: Vec<Arc<Channel>> = doc.channels().to_vec();
    for (new, &c) in made.iter().zip(&active) {
        let Some(ch) = doc.channel(c) else { continue };
        let segs = [Seg::new(ch, 0, range.start, 0), Seg::new(new, 0, new.len(), edge), Seg::new(ch, range.end, len - range.end, edge)];
        out[c] = Arc::new(build(store, &segs)?);
    }
    let mask = active.iter().fold(ChannelMask::NONE, |m, &c| m.with(c));
    finish(doc, out, label, Change::SameLength { range, channels: mask }, Shift::None)
}

/// Generated audio (f21): `frames` of new samples inserted at `range.start`, replacing `range`
/// when it is not empty. Every channel gets a signal; `producer(channel, out)` fills the next
/// `out.len()` frames of that channel's signal (called in order for each channel, in chunks of at
/// most [`BLOCK_FRAMES`], so a long tone is never held in RAM). One undoable edit named `label`.
/// `cancel` stops it between chunks ([`EditError::Cancelled`], nothing changed).
pub fn generate<F>(doc: &DocState, range: Range<u64>, frames: u64, label: &str, cancel: &AtomicBool, mut producer: F) -> Result<Edit, EditError>
where
    F: FnMut(usize, &mut [f32]) -> io::Result<()>,
{
    check_range(doc, &range)?;
    let n = doc.channel_count();
    if frames == 0 || n == 0 {
        return Ok(Edit::noop(doc, label));
    }
    let store = doc.store();
    let mut buf = vec![0.0f32; BLOCK_FRAMES];
    let mut made: Vec<Channel> = vec![Channel::new(); n];
    let mut done = 0u64;
    while done < frames {
        if cancel.load(Ordering::Relaxed) {
            return Err(EditError::Cancelled);
        }
        let m = (frames - done).min(BLOCK_FRAMES as u64) as usize;
        for (c, ch) in made.iter_mut().enumerate() {
            producer(c, &mut buf[..m])?;
            if let Some(p) = Piece::whole(store.append(&buf[..m])?) {
                ch.push(p);
            }
        }
        done += m as u64;
    }
    let len = doc.len_frames();
    let mut out: Vec<Arc<Channel>> = Vec::with_capacity(n);
    for (c, new) in made.iter().enumerate() {
        let ch = doc.channel(c).ok_or_else(|| io::Error::other("channel missing"))?;
        let segs = [Seg::new(ch, 0, range.start, 0), Seg::new(new, 0, frames, 0), Seg::new(ch, range.end, len - range.end, 0)];
        out.push(Arc::new(build(store, &segs)?));
    }
    // The frames the range becomes shift later markers (as paste does); same length moves none.
    let shift = if range.end - range.start == frames { Shift::None } else { Shift::Replace { range: range.clone(), len: frames } };
    finish(doc, out, label, Change::LengthFrom { frame: range.start }, shift)
}
