//! Run tracking, noise-scale estimation, and flat-topped pulse pairing for de-click scanning.

use std::io;

use crate::diagnostics::Region;
use crate::diagnostics::declick::params::{MAX_REGIONS, SCALE_FLOOR};
use crate::doc::DocState;

/// A run of low centres being followed in one channel.
pub(super) struct Open {
    pub(super) first: u64,
    pub(super) last: u64,
    pub(super) high: bool,
    pub(super) peak: f32,
    /// The first difference at the run's largest step (signed) and the noise scale it was judged by.
    pub(super) step: f64,
    pub(super) step_scale: f64,
    /// For a merged pulse, the edge runs it was made from (so a better pairing can undo it).
    pub(super) parts: Vec<Open>,
}

/// Per-channel scan state carried across chunks.
pub(super) struct Lane {
    pub(super) carry: Vec<f32>,
    pub(super) open: Option<Open>,
    /// Finished runs held back in case one is the first edge of a flat-topped pulse.
    pub(super) pending: Vec<Open>,
    pub(super) scale_e: f64,
    pub(super) scale_d: f64,
}

/// Median-based noise scale of one window of residuals (at least [`SCALE_FLOOR`]).
pub(in crate::diagnostics::declick) fn window_scale(win: &[f32], sorted: &mut Vec<f32>) -> f64 {
    sorted.clear();
    sorted.extend(win.iter().map(|e| e.abs()));
    let mid = sorted.len() / 2;
    let (_, med, _) = sorted.select_nth_unstable_by(mid, |a, b| a.total_cmp(b));
    (f64::from(*med) / 0.6745).max(SCALE_FLOOR)
}

/// Arithmetic mean of a sample slice, returning 0.0 for an empty slice.
fn mean(v: &[f32]) -> f64 {
    v.iter().map(|x| f64::from(*x)).sum::<f64>() / v.len().max(1) as f64
}

/// Whether runs `a` then `b` (a gap apart) are the two edges of one flat-topped pulse: steps of
/// opposite sign and similar size, no wider than `max_width` in all. Such a pulse has no second
/// difference inside it. When neither edge is strong on its own the plateau must also stand off
/// the few samples either side by about the size of the steps.
fn is_pulse(doc: &DocState, ch: usize, a: &Open, b: &Open, max_width: u64) -> io::Result<bool> {
    if b.last - a.first + 1 > max_width || a.step * b.step >= 0.0 {
        return Ok(false);
    }
    let (sa, sb) = (a.step.abs(), b.step.abs());
    if sa < 3.0 * a.step_scale || sb < 3.0 * b.step_scale || sa > 2.0 * sb || sb > 2.0 * sa {
        return Ok(false);
    }
    if a.high || b.high {
        return Ok(true);
    }
    const SIDE: u64 = 4;
    let (ls, rs) = (a.first.saturating_sub(SIDE), b.last + 1);
    let (ln, rn) = ((a.first - ls) as usize, SIDE.min(doc.len_frames().saturating_sub(rs)) as usize);
    if ln < 2 || rn < 2 {
        return Ok(false);
    }
    let mut left = vec![0.0f32; ln];
    let mut right = vec![0.0f32; rn];
    let mut mid = vec![0.0f32; (b.first - a.last + 1) as usize];
    if doc.read(ch, ls, &mut left)? != ln || doc.read(ch, rs, &mut right)? != rn || doc.read(ch, a.last, &mut mid)? != mid.len() {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length"));
    }
    let lift = mean(&mid) - (mean(&left) + mean(&right)) / 2.0;
    // The plateau's level is averaged over many samples, so it is a better measure than either step.
    Ok(lift * a.step > 0.0 && lift.abs() >= 0.6 * sa.max(sb) && lift.abs() <= 2.0 * (sa + sb))
}

/// Hand a finished run to the lane. Runs stay held while one could still pair with a later run
/// as the two edges of a pulse (so noise-sized runs on the plateau do not break the pairing); a
/// run that does pair absorbs everything held after its first edge. Held runs that are out of
/// reach, or all of them when `run` is `None`, are released. Returns true when the region cap
/// was hit.
pub(super) fn settle(doc: &DocState, regions: &mut Vec<Region>, lane: &mut Lane, ch: usize, run: Option<Open>, max_width: u64) -> io::Result<bool> {
    let mut release = |lane: &mut Lane, upto: usize| -> bool {
        for o in lane.pending.drain(..upto) {
            let width = o.last - o.first + 1;
            if o.high && width <= max_width {
                if regions.len() >= MAX_REGIONS {
                    return true;
                }
                regions.push(Region { channel: ch, start: o.first, len: width, peak: o.peak });
            }
        }
        false
    };
    let Some(r) = run else {
        let n = lane.pending.len();
        return Ok(release(lane, n));
    };
    // Of the held runs (and the edges inside held pulses) that pair with this one, take the one
    // with the sharpest edge: a noise-sized run also passes the test, but its step is smaller.
    // (index, how many of its parts to keep, the edge it pairs with)
    let mut best: Option<(usize, bool, f64)> = None;
    for (i, p) in lane.pending.iter().enumerate() {
        let score = p.step.abs().min(r.step.abs());
        if r.last - p.first < max_width && best.is_none_or(|(_, _, sc)| score > sc) && is_pulse(doc, ch, p, &r, max_width)? {
            best = Some((i, false, score));
        }
        if let Some(e) = p.parts.last() {
            let score = e.step.abs().min(r.step.abs());
            if r.last - e.first < max_width && best.is_none_or(|(_, _, sc)| score >= sc) && is_pulse(doc, ch, e, &r, max_width)? {
                best = Some((i, true, score));
            }
        }
    }
    let join = |p: Open, r: Open| {
        let step = if p.step.abs() >= r.step.abs() { p.step } else { r.step };
        Open { first: p.first, last: r.last, high: true, peak: p.peak.max(r.peak), step, step_scale: p.step_scale, parts: vec![p, r] }
    };
    match best {
        Some((i, false, _)) => {
            let tail: Vec<Open> = lane.pending.drain(i..).collect();
            if let Some(p) = tail.into_iter().next() {
                lane.pending.push(join(p, r));
            }
        }
        Some((i, true, _)) => {
            let tail: Vec<Open> = lane.pending.drain(i..).collect();
            if let Some(mut m) = tail.into_iter().next()
                && let Some(e) = m.parts.pop()
            {
                // Undo the earlier pairing: its first edge goes back to being a run of its own.
                lane.pending.extend(m.parts);
                lane.pending.push(join(e, r));
            }
        }
        None => lane.pending.push(r),
    }
    let newest = lane.pending.last().map_or(0, |o| o.last);
    let out = lane.pending.iter().take_while(|o| newest - o.first >= max_width).count();
    Ok(release(lane, out))
}
