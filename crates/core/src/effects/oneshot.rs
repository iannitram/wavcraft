//! One-shot effects on a selection (roadmap B002 and the first effects): Reverse, Amplify,
//! Normalize, Fade In and Fade Out, plus the B026 clip guard (headroom, guarded Amplify). Each is a
//! pure function `&DocState -> Edit` like the edits in [`crate::doc::edit`], and streams through
//! [`replace_range`]: 64 K-frame chunks, never the whole range in RAM. The maths comes from
//! `soundcraft-dsp`'s offline functions (`reverse`, `gain`) and its fade curves ([`FadeShape`]);
//! only the chunk bookkeeping is ours.

mod fade;
mod gain;

use std::ops::Range;
use std::sync::atomic::AtomicBool;

use soundcraft_dsp::offline;

pub use fade::{FadeCurve, FadeDir, fade, fade_label};
pub use gain::{EffectParams, MAX_GAIN_DB, amplify, amplify_guarded, headroom_db, normalize, peak};

use super::reverse::mirror_range;
use crate::doc::DocState;
use crate::doc::edit::{ChannelMask, Crossfades, Edit, EditError, replace_range};

/// Returns a permanently false cancel flag for non-cancellable one-shot passes.
pub(super) fn never() -> AtomicBool {
    AtomicBool::new(false)
}

/// Reverse: the selection played backwards. A chunk of the output is the mirror chunk of the
/// input, read straight from the document.
pub fn reverse(doc: &DocState, range: Range<u64>, channels: ChannelMask, xf: Crossfades) -> Result<Edit, EditError> {
    let active = channels.active(doc.channel_count());
    let (start, end) = (range.start, range.end);
    replace_range(doc, range, channels, "Reverse", xf, &never(), |at, _ins, outs| {
        let m = outs.first().map_or(0, |o| o.len()) as u64;
        // Output frames [at, at + m) come from the mirror slice of the range, reversed.
        let from = mirror_range(start..end, at, m as usize).start;
        let mut bufs: Vec<Vec<f32>> = Vec::with_capacity(active.len());
        for &c in &active {
            let mut v = vec![0.0f32; m as usize];
            let got = doc.read(c, from, &mut v)?;
            v.truncate(got);
            bufs.push(v);
        }
        offline::reverse(&mut bufs);
        for (o, b) in outs.iter_mut().zip(&bufs) {
            o[..b.len()].copy_from_slice(b);
        }
        Ok(())
    })
}
