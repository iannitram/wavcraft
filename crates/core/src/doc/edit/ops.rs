use std::io;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::doc::{Channel, DocState, Piece};
use crate::markers::Shift;
use crate::store::BLOCK_FRAMES;

use super::piece_build::{Seg, build, check_range, finish, paste_sources, slice, zeros};
use super::types::{
    CROP, CROP_AUDIO, CUT, CUT_AUDIO, Change, ChannelMask, Clip, Crossfades, DELETE, DELETE_AUDIO, Edit, EditError, INSERT_FILE, INSERT_SILENCE,
    PASTE, PASTE_AUDIO, PasteAt, SILENCE,
};

/// Delete `range`. With every channel in `channels`: remove it and close the gap (a `cut_join`
/// crossfade at the join). With only some: silence it in those channels and keep the length
/// (label [`DELETE_AUDIO`], `edge` crossfades, as [`silence`]).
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

/// Silence `range` in `channels`: the zero block, same length, nothing written to disk (apart
/// from the `edge` crossfades, which fade the old audio out and back in inside the range).
pub fn silence(doc: &DocState, range: Range<u64>, channels: ChannelMask, xf: Crossfades) -> Result<Edit, EditError> {
    silence_labelled(doc, range, channels, xf, SILENCE)
}

fn silence_labelled(doc: &DocState, range: Range<u64>, channels: ChannelMask, xf: Crossfades, label: &str) -> Result<Edit, EditError> {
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

/// Keep only `range`. With every channel in `channels`: everything else goes, on every channel,
/// with no crossfades (its ends become the file's). With only some (Audition: "Crop Audio"):
/// everything outside `range` is silenced in those channels and the length stays the same; the
/// other channels are untouched, and an `edge` crossfade inside each silence fades the audio out
/// and in, as [`silence`] does. An empty range is no edit (Audition greys Crop out with nothing
/// selected), and so is a range that already covers the whole file.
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
