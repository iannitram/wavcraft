//! Closed-form calculation of dirty spectrogram overview blocks after an edit.

use std::ops::Range;

/// Blocks that must be recomputed after an edit. The edit replaced `removed` frames at frame
/// `start` of the old audio with `inserted` frames; the new audio has `frames_after` frames; the
/// analysis uses `fft_len` frames per FFT. Returns the first dirty block up to one past the last,
/// or exactly `0..0` when no block is dirty.
pub fn dirty_blocks(fft_len: usize, start: usize, removed: usize, inserted: usize, frames_after: usize) -> Range<usize> {
    let fft_len = fft_len as i128;
    let hop = (fft_len / 2).max(1);
    let blocks = ((frames_after as i128 / hop + 2) / 16) as usize;
    if blocks == 0 || (removed == 0 && inserted == 0) {
        return 0..0;
    }
    // Block b reads [16*b*hop - hop/2, (16*b+15)*hop - hop/2 + fft_len).
    // Solve the two strict overlap inequalities, without walking every block.
    let first = ((start as i128 + hop / 2 - fft_len - 15 * hop).div_euclid(16 * hop) + 1).max(0) as usize;
    let last = if removed == inserted { ((start as i128 + inserted as i128 + hop / 2 + 16 * hop - 1) / (16 * hop)).max(0) as usize } else { blocks };
    let first = first.min(blocks);
    let last = last.min(blocks);
    if first < last { first..last } else { 0..0 }
}
