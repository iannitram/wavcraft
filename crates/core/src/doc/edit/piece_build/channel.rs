//! Silent channel construction and piece-range slicing.

use std::ops::Range;

use crate::doc::Channel;

/// A channel of `frames` of silence.
pub(in crate::doc::edit) fn zeros(frames: u64) -> Channel {
    let mut ch = Channel::new();
    ch.push_zeros(frames);
    ch
}

/// Push the pieces of `ch` covering `range` onto `out`, joining pieces that continue each other.
pub(super) fn push_range(out: &mut Channel, ch: &Channel, range: Range<u64>) {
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
pub(in crate::doc::edit) fn slice(ch: &Channel, range: Range<u64>) -> Channel {
    let mut out = Channel::new();
    push_range(&mut out, ch, range);
    out
}
