//! Building channels, piece splicing, crossfades, and clip channel mapping.

use std::io;
use std::ops::Range;
use std::sync::Arc;

use crate::doc::{Channel, DocState, Piece};
use crate::markers::Shift;
use crate::store::{BLOCK_FRAMES, Store};

use super::types::{Change, Clip, Edit, EditError, crossfade_gain};

pub(super) fn check_range(doc: &DocState, range: &Range<u64>) -> Result<(), EditError> {
    let len = doc.len_frames();
    if range.start > range.end || range.end > len {
        return Err(EditError::OutOfRange { range: range.clone(), len });
    }
    Ok(())
}

pub(super) fn finish(doc: &DocState, channels: Vec<Arc<Channel>>, label: &str, change: Change, shift: Shift) -> Result<Edit, EditError> {
    let mut state = DocState::from_shared(doc.store().clone(), channels, doc.sample_rate(), doc.source().clone())?;
    // Markers follow the audio (A182); the clamp is a safety net for a shift that left one past the end.
    let base = doc.markers().moved_by(&shift).map_or_else(|| doc.markers().clone(), Arc::new);
    let markers = base.clamped(state.len_frames()).map_or(base, Arc::new);
    state = state.with_markers(markers);
    // The transcript's words move with the audio by `Transcript::moved_by` (L3.3a), the same
    // rules as the markers; a same-length edit keeps them, and undo brings them back with the
    // audio.
    if matches!(shift, Shift::None) {
        if state.len_frames() == doc.len_frames() {
            state = state.with_transcript(doc.transcript().cloned());
        }
    } else {
        state = state.with_transcript(doc.transcript().map(|t| Arc::new(t.moved_by(&shift))));
    }
    let shifts = match shift {
        Shift::None => Vec::new(),
        single => vec![single],
    };
    Ok(Edit { state, label: label.to_string(), change, shifts })
}

/// A channel of `frames` of silence.
pub(super) fn zeros(frames: u64) -> Channel {
    let mut ch = Channel::new();
    ch.push_zeros(frames);
    ch
}

/// Push the pieces of `ch` covering `range` onto `out`, joining pieces that continue each other.
fn push_range(out: &mut Channel, ch: &Channel, range: Range<u64>) {
    if range.start >= range.end {
        return;
    }
    let Some((mut i, mut off)) = ch.locate(range.start) else { return };
    let mut left = range.end - range.start;
    while left > 0 {
        let Some(p) = ch.pieces().get(i) else { break };
        let take = u64::from(p.len() - off).min(left) as u32;
        if let Some(sub) = p.sub(off, off + take) {
            out.push_merged(sub);
        }
        left -= u64::from(take);
        i += 1;
        off = 0;
    }
}

/// The pieces of `ch` covering `range`, as a channel of their own.
pub(super) fn slice(ch: &Channel, range: Range<u64>) -> Channel {
    let mut out = Channel::new();
    push_range(&mut out, ch, range);
    out
}

/// Part of a source channel placed in the output, and the crossfade wanted at its start.
pub(super) struct Seg<'a> {
    src: &'a Channel,
    start: u64,
    len: u64,
    /// The crossfade wanted where this segment joins the one before it (0: a plain splice).
    fade: u64,
}

impl<'a> Seg<'a> {
    pub(super) fn new(src: &'a Channel, start: u64, len: u64, fade: u64) -> Seg<'a> {
        Seg { src, start, len, fade }
    }
}

/// A crossfade in the output: `len` frames from `at`, mixing `a` from `a_from` out and `b` from
/// `b_from` in.
struct Fade<'a> {
    at: u64,
    len: u64,
    a: &'a Channel,
    a_from: u64,
    b: &'a Channel,
    b_from: u64,
}

/// The segments one after another, with a crossfade at each join that wants one.
///
/// A crossfade of `n` frames sits as close to centred on its join as the audio allows: it needs
/// the outgoing source to run on past its end and the incoming one to start before its start,
/// and it may not reach past the next join's half of a segment (or back past the previous
/// crossfade). Where the audio runs out it shortens.
pub(super) fn build(store: &Store, segs: &[Seg<'_>]) -> io::Result<Channel> {
    let segs: Vec<&Seg<'_>> = segs.iter().filter(|s| s.len > 0).collect();
    let mut joined = Channel::new();
    for s in &segs {
        push_range(&mut joined, s.src, s.start..s.start + s.len);
    }
    let mut fades = Vec::new();
    let mut prev_end = 0u64;
    let mut p = segs.first().map_or(0, |s| s.len);
    for i in 1..segs.len() {
        let (a, b) = (segs[i - 1], segs[i]);
        let want = b.fade;
        if want > 0 {
            let a_end = a.start + a.len;
            let right_room = if segs.get(i + 1).is_some_and(|n| n.fade > 0) { b.len / 2 } else { b.len };
            let max_before = (p - prev_end).min(a_end).min(b.start);
            let max_after = right_room.min(a.src.len() - a_end).min(b.src.len() - b.start);
            let mut before = (want / 2).min(max_before);
            let after = (want - before).min(max_after);
            before = (want - after).min(max_before);
            if before + after > 0 {
                fades.push(Fade { at: p - before, len: before + after, a: a.src, a_from: a_end - before, b: b.src, b_from: b.start - before });
                prev_end = p + after;
            }
        }
        p += b.len;
    }
    if fades.is_empty() {
        return Ok(joined);
    }
    let mut out = Channel::new();
    let mut at = 0u64;
    for f in &fades {
        push_range(&mut out, &joined, at..f.at);
        for piece in fade_pieces(store, f)? {
            out.push(piece);
        }
        at = f.at + f.len;
    }
    push_range(&mut out, &joined, at..joined.len());
    Ok(out)
}

/// Write a crossfade's samples as new blocks.
fn fade_pieces(store: &Store, f: &Fade<'_>) -> io::Result<Vec<Piece>> {
    let chunk = (f.len as usize).min(BLOCK_FRAMES);
    let mut x = vec![0.0f32; chunk];
    let mut y = vec![0.0f32; chunk];
    let mut pieces = Vec::new();
    let mut done = 0u64;
    while done < f.len {
        let m = (f.len - done).min(BLOCK_FRAMES as u64) as usize;
        let (xs, ys) = (&mut x[..m], &mut y[..m]);
        if f.a.read(store, f.a_from + done, xs)? != m || f.b.read(store, f.b_from + done, ys)? != m {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "crossfade source shorter than expected"));
        }
        for (i, (o, v)) in xs.iter_mut().zip(ys.iter()).enumerate() {
            let (g_out, g_in) = crossfade_gain(done + i as u64, f.len);
            *o = (f64::from(*o) * g_out + f64::from(*v) * g_in) as f32;
        }
        if let Some(p) = Piece::whole(store.append(xs)?) {
            pieces.push(p);
        }
        done += m as u64;
    }
    Ok(pieces)
}

/// The clip channel each of the document channels in `active` gets, as `(channel, source)`:
/// channel to channel for equal counts, the one channel of a mono clip to each, or the clip's
/// channels mixed to their mean for a mono document. A clip from another store is copied in
/// (only the channels used; a mono clip once).
pub(super) fn paste_sources(store: &Store, clip: &Clip, n: usize, active: &[usize]) -> Result<Vec<(usize, Arc<Channel>)>, EditError> {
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
