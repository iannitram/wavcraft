//! Segment splicing and raised-cosine crossfade block synthesis.

use std::io;

use crate::doc::{Channel, Piece};
use crate::store::{BLOCK_FRAMES, Store};

use super::super::types::crossfade_gain;
use super::channel::push_range;

/// Part of a source channel placed in the output, and the crossfade wanted at its start.
pub(in crate::doc::edit) struct Seg<'a> {
    src: &'a Channel,
    start: u64,
    len: u64,
    /// The crossfade wanted where this segment joins the one before it (0: a plain splice).
    fade: u64,
}

impl<'a> Seg<'a> {
    pub(in crate::doc::edit) fn new(src: &'a Channel, start: u64, len: u64, fade: u64) -> Seg<'a> {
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
pub(in crate::doc::edit) fn build(store: &Store, segs: &[Seg<'_>]) -> io::Result<Channel> {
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
