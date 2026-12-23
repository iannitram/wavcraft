use std::ops::Range;

use super::super::params::SpectrogramParams;
use super::{BLOCK_HOPS, Overview};

impl Overview {
    /// Freshness and levels are exposed together; levels of blocks that are not fresh (stale, or
    /// provisional after [`Overview::follow`]) must not be used as analysis of the current samples.
    pub fn blocks(&self) -> impl Iterator<Item = (bool, &[u8])> {
        self.fresh.iter().enumerate().map(move |(b, &fresh)| (fresh, self.block(b).unwrap_or_default()))
    }

    /// Memory held, in bytes.
    pub fn bytes(&self) -> usize {
        self.levels.iter().map(|c| c.len()).sum()
    }

    /// Whether this overview can stand in for FFTs of `frames` frames of audio analysed with `p`.
    pub(in crate::spectrogram) fn serves(&self, frames: usize, p: &SpectrogramParams) -> bool {
        self.frames == frames && self.fft_len == p.fft_len() && self.floor_db == p.floor_db && self.ceil_db == p.ceil_db && self.window == p.window
    }

    /// Raise `into` (one level per bin) to the loudest of the whole blocks inside the grid range
    /// `[from, to)`, and return the part of the range those blocks cover: empty when there are none.
    pub(in crate::spectrogram) fn fold(&self, from: i64, to: i64, into: &mut [u8]) -> Range<i64> {
        let per = BLOCK_HOPS as i64;
        let first = from.saturating_add(per - 1).div_euclid(per).max(0);
        let last = to.div_euclid(per);
        let held = usize::try_from(first).ok().zip(usize::try_from(last).ok()).filter(|(first, last)| first < last);
        if held.is_some_and(|(first, last)| last > self.fresh.len() || (first..last).any(|b| !self.fresh[b] && !self.near[b])) {
            return from..from;
        }
        let Some((held_first, held_last)) = held else { return from..from };
        for b in held_first..held_last {
            let Some(block) = self.block(b) else { return from..from };
            for (level, held) in into.iter_mut().zip(block) {
                *level = (*level).max(*held);
            }
        }
        first * per..last * per
    }
}
