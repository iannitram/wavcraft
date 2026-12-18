//! Multi-resolution per-channel waveform peak overviews (`WavePeaks`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::cache::PeakBlockCache;
use super::level::{EMPTY, FANOUT, Level, LevelBuilder, coarser, finish, merge};
use crate::doc::span::EditSpan;
use crate::doc::{Channel, DocState};
use crate::store::BLOCK_FRAMES;

/// Samples per level-0 block of the peaks.
///
/// Sized for a 3 h stereo 48 kHz file (518.4 M frames). Level 0 is one `(f32, f32)` (8 bytes) per
/// block: 518.4 M / 256 = 2.025 M blocks = 16.2 MB a channel. The coarser levels add a third
/// (`FANOUT` 4): 21.6 MB a channel, 43.2 MB for two, under the 64 MB budget. At 32 it was 346 MB.
pub const PEAK_BLOCK: usize = 256;
/// Frames read at a time to build the peaks (a multiple of [`PEAK_BLOCK`]).
const PEAK_CHUNK: usize = BLOCK_FRAMES;
const _: () = assert!(PEAK_CHUNK.is_multiple_of(PEAK_BLOCK));
/// Columns a span of at least this many frames is drawn from the peaks; closer in, from samples.
/// Eight blocks: a column's edge slack (at most one block on each side) is at most an eighth of it.
pub(super) const PEAK_MIN_SPAN: f64 = (8 * PEAK_BLOCK) as f64;

/// Multi-resolution min/max overview of one channel, built from chunked store reads.
/// Blocks follow each piece's source grid, with short blocks at splice boundaries, so
/// an unaligned shift never requires rereading the unchanged suffix. Coarser levels
/// merge groups of four level-0 blocks. NaN samples are ignored.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WavePeaks {
    len: usize,
    pub(super) levels: Arc<Vec<Level>>,
    /// (exclusive frame end, exclusive block end, first block length). Runs keep the
    /// source grid after a splice without an extra frame position per level-0 block.
    runs: Arc<Vec<(usize, usize, usize)>>,
}

impl WavePeaks {
    /// Build from channel `ch` of `state`, a chunk at a time.
    pub fn build(state: &DocState, ch: usize) -> std::io::Result<WavePeaks> {
        Self::updated(state, ch, None, None)
    }

    /// [`build`](Self::build) that also reads and fills the shared block cache.
    pub(super) fn build_shared(state: &DocState, ch: usize, cache: &Mutex<PeakBlockCache>) -> std::io::Result<WavePeaks> {
        Self::updated(state, ch, None, Some(cache))
    }

    /// Reuse unchanged source-aligned blocks, including a suffix shifted by one frame, and
    /// blocks held by `cache`. Level-0 summaries that were read are recorded in `cache`.
    pub(super) fn updated(
        state: &DocState,
        ch: usize,
        previous: Option<(&WavePeaks, &Channel, EditSpan)>,
        cache: Option<&Mutex<PeakBlockCache>>,
    ) -> std::io::Result<WavePeaks> {
        let frames = usize::try_from(state.len_frames()).map_err(|_| std::io::Error::other("document too long"))?;
        let channel = state.channel(ch).ok_or_else(|| std::io::Error::other("missing peak channel"))?;
        let old0 = previous.and_then(|(old, _, _)| old.levels.first());
        let mut level0 = LevelBuilder::new(old0);
        let mut runs = Vec::new();
        let mut chunk = vec![0.0; PEAK_CHUNK.min(frames.max(1))];
        // The diff bounds the edit, but a crop (or a paste of existing audio) can also
        // share pieces inside that bound. Index those by immutable handle identity.
        let mut sources = HashMap::new();
        if let Some((_, old_channel, _)) = previous {
            let mut frame = 0usize;
            for piece in old_channel.pieces() {
                sources.entry(Arc::as_ptr(piece.block())).or_insert_with(Vec::new).push((piece, frame));
                frame += piece.len() as usize;
            }
        }
        let mut at = 0usize;
        for piece in channel.pieces() {
            let len = piece.len() as usize;
            let head = (PEAK_BLOCK - piece.offset() as usize % PEAK_BLOCK).min(len);
            let end = at + len;
            let piece_start = at;
            let shared = sources.get(&Arc::as_ptr(piece.block()));
            // This piece's block as the cache knows it. Locked once per piece, not per block.
            let cached = cache.and_then(|c| c.lock().ok()).and_then(|g| g.summaries(piece.block()));
            let mut first = true;
            while at < end {
                let width = if first { head } else { PEAK_BLOCK.min(end - at) };
                first = false;
                // A whole sub-block of the source grid, summarised before (in this or another step).
                let source = piece.offset() as usize + at - piece_start;
                let cached_value = cached
                    .as_ref()
                    .filter(|_| width == PEAK_BLOCK && source.is_multiple_of(PEAK_BLOCK))
                    .and_then(|s| s.get(source / PEAK_BLOCK).copied())
                    .filter(|v| !v.0.is_nan());
                let reused = previous.and_then(|(old, _, span)| {
                    let (old_at, limit) = if at as u64 + width as u64 <= span.at {
                        (at, end.min(span.at as usize))
                    } else if at as u64 >= span.at + span.inserted {
                        (usize::try_from(at as u64 - span.inserted + span.removed).ok()?, end)
                    } else {
                        let offset = piece.offset() as usize + at - piece_start;
                        let &(source, frame) = shared?.iter().find(|(source, _)| {
                            source.offset() as usize <= offset && source.offset() as usize + source.len() as usize >= offset + width
                        })?;
                        let within = offset - source.offset() as usize;
                        (frame + within, end.min(at + source.len() as usize - within))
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
                });
                if let Some((index, count, frames)) = reused {
                    if !level0.reuse(index, count) {
                        return Err(std::io::Error::other("peak overview reuse"));
                    }
                    at += frames;
                } else if let Some(value) = cached_value {
                    level0.push(value);
                    at += width;
                } else {
                    // Read new audio in bounded chunks, ending on this piece's source grid. Where
                    // the cache holds some of this block, read one block at a time so cached
                    // blocks behind a miss are not read again.
                    let limit = previous.map_or(end, |(_, _, span)| {
                        if at as u64 >= span.at && (at as u64) < span.at + span.inserted {
                            end.min(usize::try_from(span.at + span.inserted).unwrap_or(end)).max(at + width)
                        } else {
                            at + width
                        }
                    });
                    let mut want = if cached.is_some() { width } else { chunk.len().min(limit - at) };
                    if want < end - at {
                        want = width + (want - width) / PEAK_BLOCK * PEAK_BLOCK;
                    }
                    let buf = chunk.get_mut(..want).ok_or_else(|| std::io::Error::other("peak buffer"))?;
                    if state.read(ch, at as u64, buf)? != want {
                        return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "the document ended early"));
                    }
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
                    at += want;
                }
            }
            // Merge adjacent runs when no short block separates their grids.
            let count = level0.len;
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
        let mut peaks = Self::from_level0(frames, level0.finish(), previous.map(|(old, _, _)| old));
        peaks.runs = Arc::new(runs);
        Ok(peaks)
    }

    /// The level-0 block containing a frame, with its exact bounds.
    fn block_at(&self, frame: usize) -> Option<(usize, usize, usize)> {
        let r = self.runs.partition_point(|run| run.0 <= frame);
        let &(end, _, head) = self.runs.get(r)?;
        let (start, first) = if r == 0 {
            (0, 0)
        } else {
            let prev = self.runs.get(r - 1)?;
            (prev.0, prev.1)
        };
        let offset = frame - start;
        if offset < head {
            Some((first, start, start + head))
        } else {
            let b = (offset - head) / PEAK_BLOCK;
            let at = start + head + b * PEAK_BLOCK;
            Some((first + 1 + b, at, (at + PEAK_BLOCK).min(end)))
        }
    }

    /// Build from samples already in memory (tests).
    pub fn from_samples(samples: &[f32]) -> WavePeaks {
        let mut level0 = LevelBuilder::new(None);
        for c in samples.chunks(PEAK_BLOCK) {
            level0.push(finish(c.iter().fold(EMPTY, |acc, &s| merge(acc, (s, s)))));
        }
        WavePeaks::from_level0(samples.len(), level0.finish(), None)
    }

    /// The levels above level 0, each built from the level below. `old` is the previous overview
    /// of the same channel: a chunk whose source chunks are the very same `Arc`s as before, and
    /// whose old counterpart exists, is shared rather than merged again.
    fn from_level0(len: usize, level0: Level, old: Option<&WavePeaks>) -> WavePeaks {
        if level0.len == 0 {
            return WavePeaks { len: 0, levels: Arc::default(), runs: Arc::default() };
        }
        let runs = vec![(len, level0.len, len.min(PEAK_BLOCK))];
        let mut levels = vec![level0];
        while let Some(last) = levels.last() {
            if last.len <= 1 {
                break;
            }
            let at = levels.len();
            let old_pair = old.and_then(|o| Some((o.levels.get(at.checked_sub(1)?)?, o.levels.get(at)?)));
            let next = coarser(last, old_pair);
            levels.push(next);
        }
        WavePeaks { len, levels: Arc::new(levels), runs: Arc::new(runs) }
    }

    /// Samples the overview was built from.
    pub fn len_samples(&self) -> usize {
        self.len
    }

    /// The overview as plain data (samples, then each level's (min, max)), for the peak cache.
    /// The levels are copied out flat; the cache file's bytes do not depend on the chunking.
    pub fn to_parts(&self) -> (usize, Vec<Vec<(f32, f32)>>) {
        (self.len, self.levels.iter().map(Level::to_flat).collect())
    }

    /// Rebuild from [`to_parts`](Self::to_parts). `None` when the levels cannot be for `len`
    /// samples (a corrupt cache file).
    pub fn from_parts(len: usize, levels: Vec<Vec<(f32, f32)>>) -> Option<WavePeaks> {
        let runs = if len == 0 { Vec::new() } else { vec![(len, len.div_ceil(PEAK_BLOCK), len.min(PEAK_BLOCK))] };
        Self::from_layout_parts(len, levels, runs)
    }

    pub(crate) fn layout(&self) -> &[(usize, usize, usize)] {
        &self.runs
    }

    pub(crate) fn from_layout_parts(len: usize, levels: Vec<Vec<(f32, f32)>>, runs: Vec<(usize, usize, usize)>) -> Option<Self> {
        let (mut frame, mut block) = (0, 0);
        for &(end, count, head) in &runs {
            if end <= frame || head == 0 || head > PEAK_BLOCK || head > end - frame || count != block + 1 + (end - frame - head).div_ceil(PEAK_BLOCK)
            {
                return None;
            }
            (frame, block) = (end, count);
        }
        let levels: Vec<Level> = levels.iter().map(|l| Level::from_flat(l)).collect();
        if frame != len || levels.first().map_or(0, |l| l.len) != block {
            return None;
        }
        Some(Self { len, levels: Arc::new(levels), runs: Arc::new(runs) })
    }

    /// Bytes held.
    pub fn bytes(&self) -> usize {
        self.levels.iter().map(Level::bytes).sum::<usize>() + self.runs.len() * std::mem::size_of::<(usize, usize, usize)>()
    }

    /// (min, max) over `[start, end)`, clamped to the data; blocks at the edges contribute whole,
    /// so the result always contains the true range. `(0, 0)` for an empty range.
    pub fn minmax(&self, start: usize, end: usize) -> (f32, f32) {
        let end = end.min(self.len);
        if start >= end {
            return (0.0, 0.0);
        }
        let mut lo = self.block_at(start).map_or(0, |b| b.0);
        let mut hi = self.block_at(end - 1).map_or(0, |b| b.0 + 1);
        let mut acc = EMPTY;
        let mut lvl = 0usize;
        while lo < hi {
            let Some(level) = self.levels.get(lvl) else { break };
            let has_parent = lvl + 1 < self.levels.len();
            if !has_parent || hi - lo < 2 * FANOUT {
                for i in lo..hi.min(level.len) {
                    acc = merge(acc, level.get(i).unwrap_or(EMPTY));
                }
                break;
            }
            while !lo.is_multiple_of(FANOUT) && lo < hi {
                acc = merge(acc, level.get(lo).unwrap_or(EMPTY));
                lo += 1;
            }
            while !hi.is_multiple_of(FANOUT) && hi > lo {
                hi -= 1;
                acc = merge(acc, level.get(hi).unwrap_or(EMPTY));
            }
            lo /= FANOUT;
            hi /= FANOUT;
            lvl += 1;
        }
        finish(acc)
    }

    /// Per-column (min, max) for `cols` columns over `[start, end)`; columns outside the data are
    /// `(0, 0)`. Each column covers at least one sample.
    pub fn columns(&self, start: f64, end: f64, cols: usize) -> Vec<(f32, f32)> {
        let cols = cols.min(1 << 20);
        let mut out = vec![(0.0, 0.0); cols];
        if cols == 0 || !start.is_finite() || !end.is_finite() || end <= start || self.len == 0 {
            return out;
        }
        let span = (end - start) / cols as f64;
        let len = self.len as f64;
        for (c, slot) in out.iter_mut().enumerate() {
            let s = start + span * c as f64;
            let e = start + span * (c + 1) as f64;
            if e <= 0.0 || s >= len {
                continue;
            }
            let si = s.max(0.0).floor();
            let ei = e.min(len).ceil().max(si + 1.0);
            *slot = self.minmax(si as usize, ei as usize);
        }
        out
    }
}
