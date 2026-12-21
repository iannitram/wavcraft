//! Helper routines for incremental peak-overview building.

use std::sync::Mutex;

use crate::Piece;
use crate::doc::Channel;
use crate::doc::span::EditSpan;
use crate::document::cache::PeakBlockCache;
use crate::document::level::{EMPTY, LevelBuilder, finish, merge};
use crate::document::peaks::{PEAK_BLOCK, WavePeaks};

/// Find a contiguous run of previously built level-0 blocks that can be reused at `at`.
pub(super) fn find_reused(
    previous: Option<(&WavePeaks, &Channel, EditSpan)>,
    shared: Option<&[(&Piece, usize)]>,
    at: usize,
    end: usize,
    width: usize,
    source: usize,
) -> Option<(usize, usize, usize)> {
    let (old, _, span) = previous?;
    let (old_at, limit) = if at as u64 + width as u64 <= span.at {
        (at, end.min(span.at as usize))
    } else if at as u64 >= span.at + span.inserted {
        (usize::try_from(at as u64 - span.inserted + span.removed).ok()?, end)
    } else {
        let &(src, frame) =
            shared?.iter().find(|(src, _)| src.offset() as usize <= source && src.offset() as usize + src.len() as usize >= source + width)?;
        let within = source - src.offset() as usize;
        (frame + within, end.min(at + src.len() as usize - within))
    };
    let (index, start, stop) = old.block_at(old_at)?;
    if start != old_at || stop != old_at + width {
        return None;
    }
    let run = old.runs.get(old.runs.partition_point(|run| run.0 <= old_at))?;
    let count = if width == PEAK_BLOCK { ((limit - at).min(run.0 - old_at) / PEAK_BLOCK).max(1) } else { 1 };
    // Only if the earlier level really holds those blocks.
    old.levels.first().filter(|l| index.checked_add(count).is_some_and(|end| end <= l.len))?;
    Some((index, count, width * count))
}

/// Compute how many frames to read on a cache/reuse miss, aligned to the piece's source grid.
pub(super) fn compute_want(
    previous: Option<(&WavePeaks, &Channel, EditSpan)>,
    has_cached: bool,
    chunk_len: usize,
    at: usize,
    end: usize,
    width: usize,
) -> usize {
    let limit = previous.map_or(end, |(_, _, span)| {
        if at as u64 >= span.at && (at as u64) < span.at + span.inserted {
            end.min(usize::try_from(span.at + span.inserted).unwrap_or(end)).max(at + width)
        } else {
            at + width
        }
    });
    let mut want = if has_cached { width } else { chunk_len.min(limit - at) };
    if want < end - at {
        want = width + (want - width) / PEAK_BLOCK * PEAK_BLOCK;
    }
    want
}

/// Summarize a freshly read audio chunk into `level0` and record whole sub-blocks in `cache`.
pub(super) fn summarize_chunk(
    buf: &[f32],
    width: usize,
    source: usize,
    level0: &mut LevelBuilder<'_>,
    piece: &Piece,
    cache: Option<&Mutex<PeakBlockCache>>,
) {
    let (head_samples, rest) = buf.split_at(width);
    let head_value = finish(head_samples.iter().fold(EMPTY, |acc, &s| merge(acc, (s, s))));
    level0.push(head_value);
    // Whole sub-blocks read here, by their index in the source block, for the cache.
    let mut fresh = Vec::new();
    if width == PEAK_BLOCK && source.is_multiple_of(PEAK_BLOCK) {
        fresh.push((source / PEAK_BLOCK, head_value));
    }
    for (j, c) in rest.chunks(PEAK_BLOCK).enumerate() {
        let value = finish(c.iter().fold(EMPTY, |acc, &s| merge(acc, (s, s))));
        level0.push(value);
        let s = source + width + j * PEAK_BLOCK;
        if c.len() == PEAK_BLOCK && s.is_multiple_of(PEAK_BLOCK) {
            fresh.push((s / PEAK_BLOCK, value));
        }
    }
    if let Some(mut shared) = cache.and_then(|c| c.lock().ok()) {
        for (k, value) in fresh {
            shared.record(piece.block(), k, value);
        }
    }
}

/// Append a piece run or merge it into the previous run when their grids align.
pub(super) fn push_or_merge_run(runs: &mut Vec<(usize, usize, usize)>, end: usize, count: usize, head: usize) {
    let mut joined = false;
    if let Some(&(last_end, last_count, last_head)) = runs.last() {
        let start = runs.get(runs.len().saturating_sub(2)).filter(|_| runs.len() > 1).map_or(0, |r: &(usize, usize, usize)| r.0);
        let last_len = last_end - start;
        let tail = if last_len == last_head { last_head } else { (last_len - last_head - 1) % PEAK_BLOCK + 1 };
        if tail == PEAK_BLOCK && head == PEAK_BLOCK {
            if let Some(last) = runs.last_mut() {
                *last = (end, count, last_head);
            }
            joined = true;
        }
        debug_assert!(count >= last_count);
    }
    if !joined {
        runs.push((end, count, head));
    }
}
