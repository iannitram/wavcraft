mod assemble;
mod build;
mod edit;
mod follow;
mod query;
mod refresh;
mod runs;

use std::sync::Arc;

use crate::settings::SpecWindow;

/// How many FFTs of the grid one block of an [`Overview`] holds.
///
/// A block costs one byte per frequency bin, which comes to one byte per 16 frames at any FFT
/// length: 10.8 MB for an hour of one channel at 48 kHz, 1.6 % of what its samples take. A
/// column still runs the FFTs at its two ends that fill no whole block, 15 on average, and they
/// are nearly all a far view costs. So blocks twice as long would halve the memory and double the
/// time of every far view (measured: 6 to 20 ms for three hours against 4 to 10 ms).
pub const BLOCK_HOPS: usize = 16;
/// Blocks per chunk of an [`Overview`]'s levels. Chunks are fixed-size and shared by `Arc`, so an
/// edit allocates the chunks it changes and not the whole file's levels again.
const CHUNK_BLOCKS: usize = 64;

/// One channel's spectrogram at a coarse time step, for drawing views far zoomed out without
/// analysing all the audio on screen again.
///
/// It holds, for each block of [`BLOCK_HOPS`] FFTs of the zoomed-out grid, the level of the
/// loudest of them in every frequency bin. It depends on the FFT length, the window and the dB scale it was
/// built for, not on the frequency axis or the picture's size.
#[derive(Debug, Clone, PartialEq)]
pub struct Overview {
    fft_len: usize,
    floor_db: f32,
    ceil_db: f32,
    window: SpecWindow,
    /// Length of the audio it was built from, in frames.
    frames: usize,
    /// Frequency bins per block: 0 Hz to Nyquist.
    bins: usize,
    /// One level per bin, block after block, in chunks of [`CHUNK_BLOCKS`] blocks (the last may be
    /// shorter). Only whole blocks are kept. A step shares the chunks it does not change.
    levels: Vec<Arc<Vec<u8>>>,
    /// True where the block equals a full build's.
    fresh: Vec<bool>,
    /// True where the block is provisional (see `follow`): drawn until it is analysed again.
    /// A block that is neither must be analysed before it contributes to a picture.
    near: Vec<bool>,
}

impl Overview {
    /// The levels of block `b`, one per bin.
    fn block(&self, b: usize) -> Option<&[u8]> {
        let chunk = self.levels.get(b / CHUNK_BLOCKS)?;
        let at = (b % CHUNK_BLOCKS) * self.bins;
        chunk.get(at..at + self.bins)
    }
}

/// Blocks in chunk `chunk` of an overview of `blocks` blocks (every chunk but the last is full).
fn chunk_blocks(blocks: usize, chunk: usize) -> usize {
    blocks.saturating_sub(chunk * CHUNK_BLOCKS).min(CHUNK_BLOCKS)
}
