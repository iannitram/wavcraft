use std::ops::Range;

use super::reach::{Reach, window};

/// Moves `edge` to the quietest `2 * reach.half` frames within `reach.energy` of it (on a tie,
/// the one nearest the edge), then to the nearest zero crossing within `reach.zero` of that
/// point. `mono` holds frames `first..first + mono.len()`. When `mono` does not cover the
/// search, or holds no crossing near the quiet point, the edge stays where the step before left
/// it.
pub fn quiet_edge(edge: u64, mono: &[f32], first: u64, reach: &Reach) -> u64 {
    if reach.energy == 0 && reach.zero == 0 {
        return edge;
    }
    let end = first + mono.len() as u64;
    if edge < first || edge > end {
        return edge;
    }
    // Centres whose measure [c - half, c + half) lies inside the window.
    let lo = edge.saturating_sub(reach.energy).max(first + reach.half);
    let hi = edge.saturating_add(reach.energy).min(end.saturating_sub(reach.half));
    if hi < lo {
        return edge;
    }
    let mut sums = Vec::with_capacity(mono.len() + 1);
    let mut total = 0.0f64;
    sums.push(total);
    for s in mono {
        total += f64::from(*s) * f64::from(*s);
        sums.push(total);
    }
    let at = |frame: u64| (frame - first) as usize;
    let energy = |c: u64| sums[at(c + reach.half)] - sums[at(c - reach.half)];
    let mut best = (f64::INFINITY, u64::MAX, edge);
    for c in lo..=hi {
        let e = energy(c);
        let dist = c.abs_diff(edge);
        if e < best.0 - 1e-12 || ((e - best.0).abs() <= 1e-12 && dist < best.1) {
            best = (e, dist, c);
        }
    }
    let valley = best.2;
    let crosses = |i: u64| i > first && i < end && (mono[at(i)] == 0.0 || (mono[at(i - 1)] < 0.0) != (mono[at(i)] < 0.0));
    for d in 0..=reach.zero {
        if let Some(i) = valley.checked_sub(d).filter(|&i| crosses(i)) {
            return i;
        }
        if crosses(valley + d) {
            return valley + d;
        }
    }
    valley
}

/// [`quiet_edge`] on both edges of each cut in `ranges` (sorted, non-overlapping) in a file of
/// `len` frames. `read(frames)` gives the mono window for one edge, or `None` (that edge then
/// stays). An edge at the start or end of the file stays, since nothing is joined there. A cut
/// keeps its order and never starts before the previous cut's end; a cut whose moved edges would
/// meet or cross keeps its original edges.
pub fn quiet_ranges(ranges: &[Range<u64>], len: u64, reach: &Reach, mut read: impl FnMut(Range<u64>) -> Option<Vec<f32>>) -> Vec<Range<u64>> {
    if reach.energy == 0 && reach.zero == 0 {
        let mut out = Vec::with_capacity(ranges.len());
        let mut last_end = 0;
        for r in ranges {
            let start = r.start.max(last_end).min(len);
            let end = r.end.min(len);
            if end > start {
                last_end = end;
                out.push(start..end);
            }
        }
        return out;
    }
    let mut move_edge = |edge: u64| {
        if edge == 0 || edge >= len {
            return edge.min(len);
        }
        let frames = window(edge, reach, len);
        let first = frames.start;
        match read(frames) {
            Some(mono) => quiet_edge(edge, &mono, first, reach),
            None => edge,
        }
    };
    let mut out: Vec<Range<u64>> = Vec::with_capacity(ranges.len());
    let mut last_end = 0;
    for r in ranges {
        let start = move_edge(r.start).max(last_end);
        let end = move_edge(r.end).min(len);
        let moved = if end > start { start..end } else { r.start.max(last_end)..r.end.min(len) };
        if moved.end > moved.start {
            last_end = moved.end;
            out.push(moved);
        }
    }
    out
}
