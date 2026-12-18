//! Range removal and trimming edits: [`delete`] and [`crop`].

use std::ops::Range;
use std::sync::Arc;

use crate::doc::DocState;
use crate::doc::edit::piece_build::{Seg, build, check_range, finish, slice, zeros};
use crate::doc::edit::types::{CROP, CROP_AUDIO, Change, ChannelMask, Crossfades, DELETE, DELETE_AUDIO, Edit, EditError};
use crate::markers::Shift;

use super::silence::silence_labelled;

/// Delete `range`. With every channel in `channels`: remove it and close the gap (a `cut_join`
/// crossfade at the join). With only some: silence it in those channels and keep the length
/// (label [`DELETE_AUDIO`], `edge` crossfades, as [`silence`](super::silence::silence)).
pub fn delete(doc: &DocState, range: Range<u64>, channels: ChannelMask, xf: Crossfades) -> Result<Edit, EditError> {
    check_range(doc, &range)?;
    let n = doc.channel_count();
    if range.is_empty() || channels.within(n) == ChannelMask::NONE {
        return Ok(Edit::noop(doc, DELETE));
    }
    if !channels.covers_all(n) {
        return silence_labelled(doc, range, channels, xf, DELETE_AUDIO);
    }
    let len = doc.len_frames();
    let join = Crossfades::frames(xf.cut_join, doc.sample_rate());
    let mut out = Vec::with_capacity(n);
    for ch in doc.channels() {
        let segs = [Seg::new(ch, 0, range.start, 0), Seg::new(ch, range.end, len - range.end, join)];
        out.push(Arc::new(build(doc.store(), &segs)?));
    }
    finish(doc, out, DELETE, Change::LengthFrom { frame: range.start }, Shift::Delete(range.clone()))
}

/// Keep only `range`. With every channel in `channels`: everything else goes, on every channel,
/// with no crossfades (its ends become the file's). With only some (Audition: "Crop Audio"):
/// everything outside `range` is silenced in those channels and the length stays the same; the
/// other channels are untouched, and an `edge` crossfade inside each silence fades the audio out
/// and in, as [`silence`](super::silence::silence) does. An empty range is no edit (Audition greys
/// Crop out with nothing selected), and so is a range that already covers the whole file.
pub fn crop(doc: &DocState, range: Range<u64>, channels: ChannelMask, xf: Crossfades) -> Result<Edit, EditError> {
    check_range(doc, &range)?;
    let n = doc.channel_count();
    let mask = channels.within(n);
    let len = doc.len_frames();
    if range.is_empty() || (range.start == 0 && range.end == len) || mask == ChannelMask::NONE {
        return Ok(Edit::noop(doc, CROP));
    }
    if mask.covers_all(n) {
        let out = doc.channels().iter().map(|ch| Arc::new(slice(ch, range.clone()))).collect();
        return finish(doc, out, CROP, Change::LengthFrom { frame: 0 }, Shift::Crop(range.clone()));
    }
    let edge = Crossfades::frames(xf.edge, doc.sample_rate());
    let before = zeros(range.start);
    let after = zeros(len - range.end);
    let mut out = Vec::with_capacity(n);
    for (c, ch) in doc.channels().iter().enumerate() {
        if mask.contains(c) {
            let segs = [
                Seg::new(&before, 0, before.len(), 0),
                Seg::new(ch, range.start, range.end - range.start, edge),
                Seg::new(&after, 0, after.len(), edge),
            ];
            out.push(Arc::new(build(doc.store(), &segs)?));
        } else {
            out.push(ch.clone());
        }
    }
    finish(doc, out, CROP_AUDIO, Change::SameLength { range: 0..len, channels: mask }, Shift::None)
}
