//! Chunked store building and incremental peak-overview updates.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::{PEAK_BLOCK, WavePeaks};
use crate::doc::span::EditSpan;
use crate::doc::{Channel, DocState};
use crate::document::cache::PeakBlockCache;
use crate::document::level::LevelBuilder;
use crate::store::BLOCK_FRAMES;

mod helpers;
use helpers::{compute_want, find_reused, push_or_merge_run, summarize_chunk};

/// Frames read at a time to build the peaks (a multiple of [`PEAK_BLOCK`]).
const PEAK_CHUNK: usize = BLOCK_FRAMES;
const _: () = assert!(PEAK_CHUNK.is_multiple_of(PEAK_BLOCK));

impl WavePeaks {
    /// Build from channel `ch` of `state`, a chunk at a time.
    pub fn build(state: &DocState, ch: usize) -> std::io::Result<WavePeaks> {
        Self::updated(state, ch, None, None)
    }

    /// [`build`](Self::build) that also reads and fills the shared block cache.
    pub(in crate::document) fn build_shared(state: &DocState, ch: usize, cache: &Mutex<PeakBlockCache>) -> std::io::Result<WavePeaks> {
        Self::updated(state, ch, None, Some(cache))
    }

    /// Reuse unchanged source-aligned blocks, including a suffix shifted by one frame, and
    /// blocks held by `cache`. Level-0 summaries that were read are recorded in `cache`.
    pub(in crate::document) fn updated(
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
                let reused = find_reused(previous, shared.map(Vec::as_slice), at, end, width, source);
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
                    let want = compute_want(previous, cached.is_some(), chunk.len(), at, end, width);
                    let buf = chunk.get_mut(..want).ok_or_else(|| std::io::Error::other("peak buffer"))?;
                    if state.read(ch, at as u64, buf)? != want {
                        return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "the document ended early"));
                    }
                    summarize_chunk(buf, width, source, &mut level0, piece, cache);
                    at += want;
                }
            }
            // Merge adjacent runs when no short block separates their grids.
            push_or_merge_run(&mut runs, end, level0.len, head);
        }
        let mut peaks = Self::from_level0(frames, level0.finish(), previous.map(|(old, _, _)| old));
        peaks.runs = Arc::new(runs);
        Ok(peaks)
    }
}
