//! Brute-force reference implementation and deterministic PRNG harness for testing `dirty_blocks`.

use std::ops::Range;

use super::dirty_blocks;

/// Seed for the random comparison. Fixed, so a failing case reproduces.
pub(super) const SEED: u64 = 0x1036_D1A7;
/// Number of random cases generated from `SEED` in the random comparison.
pub(super) const RANDOM_CASES: usize = 20_000;
pub(super) const FFT_LENS: [usize; 12] = [1, 2, 3, 16, 255, 256, 512, 1024, 2048, 4096, 8192, 32768];

/// The previous build of `dirty_blocks`, copied verbatim from `origin/main`: it walks every
/// block. The closed form must agree with it everywhere.
fn brute_force(fft_len: usize, start: usize, removed: usize, inserted: usize, frames_after: usize) -> Range<usize> {
    // Step 1: Calculate hop and blocks
    let fft_len = i64::try_from(fft_len).unwrap_or(i64::MAX);
    let start = i64::try_from(start).unwrap_or(i64::MAX);
    let removed = i64::try_from(removed).unwrap_or(i64::MAX);
    let inserted = i64::try_from(inserted).unwrap_or(i64::MAX);
    let frames_after = i64::try_from(frames_after).unwrap_or(i64::MAX);

    let hop = (fft_len / 2).max(1);
    let blocks = (frames_after / hop + 2) / 16;

    // If no blocks, return empty range
    if blocks == 0 {
        return 0..0;
    }

    // If no change, return empty range
    if removed == 0 && inserted == 0 {
        return 0..0;
    }

    // Determine the affected span
    let end = if removed == inserted { start + inserted } else { i64::MAX };

    // Find dirty blocks
    let mut lowest = blocks;
    let mut highest = -1;

    for b in 0..blocks {
        let first = 16 * b * hop - hop / 2;
        let last = (16 * b + 15) * hop - hop / 2 + fft_len;

        // A block is dirty if it overlaps with the edit
        if first < end && last > start {
            lowest = lowest.min(b);
            highest = highest.max(b);
        }
    }

    // Return the range of dirty blocks
    if highest >= 0 { (lowest as usize)..(highest as usize + 1) } else { 0..0 }
}

/// Small deterministic generator (64-bit LCG with Knuth's MMIX constants). No dependencies.
pub(super) struct Lcg(pub(super) u64);

impl Lcg {
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 32
    }

    /// A value in `0..n`, for `1 <= n < 2^32`.
    pub(super) fn below(&mut self, n: u64) -> u64 {
        self.draw() % n
    }

    /// An edit length: 1..=200 or 1..=200,000, half the time each.
    pub(super) fn edit_len(&mut self) -> usize {
        if self.below(2) == 0 { 1 + self.below(200) as usize } else { 1 + self.below(200_000) as usize }
    }
}

/// Compares the closed form with the brute force, and names the inputs if they disagree.
pub(super) fn check(fft_len: usize, start: usize, removed: usize, inserted: usize, frames_after: usize) {
    let closed = dirty_blocks(fft_len, start, removed, inserted, frames_after);
    let brute = brute_force(fft_len, start, removed, inserted, frames_after);
    assert_eq!(
        closed, brute,
        "disagreement: fft_len={fft_len} start={start} removed={removed} inserted={inserted} frames_after={frames_after} (seed {SEED:#x})"
    );
}
