//! Clipboard and file-insertion edits: [`copy`], [`cut`], [`paste`], and [`insert_file`].

use std::ops::Range;
use std::sync::Arc;

use crate::doc::edit::piece_build::{Seg, build, check_range, finish, paste_sources, slice, zeros};
use crate::doc::edit::types::{CUT, CUT_AUDIO, Change, ChannelMask, Clip, Crossfades, Edit, EditError, INSERT_FILE, PASTE, PASTE_AUDIO, PasteAt};
use crate::doc::{Channel, DocState};
use crate::markers::Shift;

use super::delete;

/// Copy `range` of the channels in `channels` (in channel order). Shares blocks; no sample copy.
pub fn copy(doc: &DocState, range: Range<u64>, channels: ChannelMask) -> Result<Clip, EditError> {
    check_range(doc, &range)?;
    let chans =
        channels.active(doc.channel_count()).into_iter().filter_map(|c| doc.channel(c)).map(|ch| Arc::new(slice(ch, range.clone()))).collect();
    Ok(Clip { store: doc.store().clone(), channels: chans, sample_rate: doc.sample_rate(), sample_format: doc.source().sample_format })
}

/// Copy, then [`delete`]: the clip holds the channels in `channels`, and the document loses
/// `range` (all channels) or has it silenced (some channels).
pub fn cut(doc: &DocState, range: Range<u64>, channels: ChannelMask, xf: Crossfades) -> Result<(Edit, Clip), EditError> {
    let clip = copy(doc, range.clone(), channels)?;
    let mut edit = delete(doc, range, channels, xf)?;
    edit.label = if channels.covers_all(doc.channel_count()) { CUT } else { CUT_AUDIO }.to_string();
    Ok((edit, clip))
}

/// Paste `clip` at a frame or over a range, into the channels in `channels`.
///
/// Equal channel counts paste channel to channel; a mono clip goes to every channel it pastes
/// into; a clip of several channels into a mono document is mixed to mono (their mean, (L+R)/2
/// for stereo, as Audition writes: the only case that makes new blocks, apart from a clip from
/// another document's store, which is copied in). A clip at another sample rate is refused.
///
/// With every channel in `channels`, `Insert` puts the clip in and `Replace` puts it in place of
/// the range. With only some (Audition: "Paste Audio", seen at a cursor mid-file) the clip
/// overwrites those channels from the insert frame, or from the start of a `Replace` range
/// whatever that range's length, for the clip's length, and the other channels are untouched.
/// When that runs past the end of the file (#60, Audition 26.5 checked 2026-10-23) the file
/// grows to `start + clip_len`: the active channels take the whole clip and every other channel
/// keeps its audio and is padded with exact silence to the new end; the step reports
/// [`Change::LengthFrom`]. Otherwise the length stays the same and the step reports the
/// overwritten stretch as its [`Change::SameLength`] range, the one to select afterwards.
pub fn paste(doc: &DocState, at: PasteAt, clip: &Clip, channels: ChannelMask, xf: Crossfades) -> Result<Edit, EditError> {
    let range = match &at {
        PasteAt::Insert(f) => *f..*f,
        PasteAt::Replace(r) => r.clone(),
    };
    check_range(doc, &range)?;
    if clip.sample_rate != doc.sample_rate() {
        return Err(EditError::SampleRate { clip: clip.sample_rate, doc: doc.sample_rate() });
    }
    let n = doc.channel_count();
    let k = clip.channel_count();
    let clip_len = clip.len_frames();
    let mask = channels.within(n);
    if clip_len == 0 || k == 0 || mask == ChannelMask::NONE {
        return Ok(Edit::noop(doc, PASTE));
    }
    let store = doc.store();
    let len = doc.len_frames();
    let edge = Crossfades::frames(xf.edge, doc.sample_rate());
    if !mask.covers_all(n) {
        if range.start + clip_len <= len {
            // Overwrite in place: `[range.start, range.start + clip_len)` of the active channels.
            let end = range.start + clip_len;
            let mut out: Vec<Arc<Channel>> = doc.channels().to_vec();
            for (c, src) in paste_sources(store, clip, n, &mask.active(n))? {
                let Some(ch) = doc.channel(c) else { continue };
                let segs = [Seg::new(ch, 0, range.start, 0), Seg::new(&src, 0, clip_len, edge), Seg::new(ch, end, len - end, edge)];
                out[c] = Arc::new(build(store, &segs)?);
            }
            return finish(doc, out, PASTE_AUDIO, Change::SameLength { range: range.start..end, channels: mask }, Shift::None);
        }
        // #60 (Audition 26.5, owner-recorded 2026-10-23): the clip runs past the end of the file,
        // so the file grows to `range.start + clip_len`: the active channels take the whole clip
        // and every other channel keeps its audio and is padded with exact silence to the new end.
        // No surviving audio moves, so the markers keep their places (`Shift::None`).
        let new_len = range.start + clip_len;
        let pad = new_len - len;
        let zeros = zeros(pad);
        let mut out: Vec<Arc<Channel>> = doc.channels().to_vec();
        for (c, src) in paste_sources(store, clip, n, &mask.active(n))? {
            let Some(ch) = doc.channel(c) else { continue };
            let segs = [Seg::new(ch, 0, range.start, 0), Seg::new(&src, 0, clip_len, edge)];
            out[c] = Arc::new(build(store, &segs)?);
        }
        for (c, ch) in doc.channels().iter().enumerate() {
            if !mask.contains(c) {
                let segs = [Seg::new(ch, 0, len, 0), Seg::new(&zeros, 0, pad, edge)];
                out[c] = Arc::new(build(store, &segs)?);
            }
        }
        return finish(doc, out, PASTE_AUDIO, Change::LengthFrom { frame: range.start }, Shift::None);
    }
    let mut out = Vec::with_capacity(n);
    for (c, src) in paste_sources(store, clip, n, &mask.active(n))? {
        let Some(ch) = doc.channel(c) else { continue };
        let segs = [Seg::new(ch, 0, range.start, 0), Seg::new(&src, 0, clip_len, edge), Seg::new(ch, range.end, len - range.end, edge)];
        out.push(Arc::new(build(store, &segs)?));
    }
    let change = if range.end - range.start == clip_len {
        Change::SameLength { range: range.start..range.end, channels: mask }
    } else {
        Change::LengthFrom { frame: range.start }
    };
    let shift = if range.end - range.start == clip_len { Shift::None } else { Shift::Replace { range: range.clone(), len: clip_len } };
    finish(doc, out, PASTE, change, shift)
}

/// Insert > Audio from File: put all of `file` (opened into the same store as `doc`, so its blocks
/// are shared and nothing is copied) at `at`, into every channel, as one step labelled
/// [`INSERT_FILE`]. Channels and sample rate follow [`paste`]: a mono file goes to every channel,
/// a stereo file into a mono document is mixed to mono, and another sample rate is refused
/// ([`EditError::SampleRate`]; converting is another feature).
pub fn insert_file(doc: &DocState, at: PasteAt, file: &DocState, xf: Crossfades) -> Result<Edit, EditError> {
    let mut edit = paste(doc, at, &Clip::of_document(file), ChannelMask::ALL, xf)?;
    if !edit.is_noop() {
        edit.label = INSERT_FILE.to_string();
    }
    Ok(edit)
}
