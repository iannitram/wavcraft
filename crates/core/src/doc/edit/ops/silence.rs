//! Silence edits: [`silence`] and [`insert_silence`].

use std::ops::Range;
use std::sync::Arc;

use crate::doc::DocState;
use crate::doc::edit::piece_build::{Seg, build, check_range, finish, zeros};
use crate::doc::edit::types::{Change, ChannelMask, Crossfades, Edit, EditError, INSERT_SILENCE, SILENCE};
use crate::markers::Shift;

/// Silence `range` in `channels`: the zero block, same length, nothing written to disk (apart
/// from the `edge` crossfades, which fade the old audio out and back in inside the range).
pub fn silence(doc: &DocState, range: Range<u64>, channels: ChannelMask, xf: Crossfades) -> Result<Edit, EditError> {
    silence_labelled(doc, range, channels, xf, SILENCE)
}

pub(super) fn silence_labelled(doc: &DocState, range: Range<u64>, channels: ChannelMask, xf: Crossfades, label: &str) -> Result<Edit, EditError> {
    check_range(doc, &range)?;
    let n = doc.channel_count();
    let mask = channels.within(n);
    if range.is_empty() || mask == ChannelMask::NONE {
        return Ok(Edit::noop(doc, label));
    }
    let len = doc.len_frames();
    let edge = Crossfades::frames(xf.edge, doc.sample_rate());
    let zeros = zeros(range.end - range.start);
    let mut out = Vec::with_capacity(n);
    for (c, ch) in doc.channels().iter().enumerate() {
        if mask.contains(c) {
            let segs = [Seg::new(ch, 0, range.start, 0), Seg::new(&zeros, 0, zeros.len(), edge), Seg::new(ch, range.end, len - range.end, edge)];
            out.push(Arc::new(build(doc.store(), &segs)?));
        } else {
            out.push(ch.clone());
        }
    }
    finish(doc, out, label, Change::SameLength { range, channels: mask }, Shift::None)
}

/// Insert `frames` of silence at `at` on every channel; the rest moves later.
pub fn insert_silence(doc: &DocState, at: u64, frames: u64, xf: Crossfades) -> Result<Edit, EditError> {
    check_range(doc, &(at..at))?;
    if frames == 0 {
        return Ok(Edit::noop(doc, INSERT_SILENCE));
    }
    let len = doc.len_frames();
    let edge = Crossfades::frames(xf.edge, doc.sample_rate());
    let zeros = zeros(frames);
    let mut out = Vec::with_capacity(doc.channel_count());
    for ch in doc.channels() {
        let segs = [Seg::new(ch, 0, at, 0), Seg::new(&zeros, 0, frames, edge), Seg::new(ch, at, len - at, edge)];
        out.push(Arc::new(build(doc.store(), &segs)?));
    }
    finish(doc, out, INSERT_SILENCE, Change::LengthFrom { frame: at }, Shift::Insert { at, len: frames })
}
