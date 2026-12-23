use std::sync::Arc;

use rayon::prelude::*;

use super::super::analysis::{Analysis, Samples};
use super::super::params::SpectrogramParams;
use super::{BLOCK_HOPS, CHUNK_BLOCKS, Overview, chunk_blocks};

impl Overview {
    /// Analyse all of `samples` with `p`'s FFT length and dB scale. This runs every FFT a view of
    /// the whole file would, once.
    pub fn build(samples: &[f32], p: &SpectrogramParams) -> Overview {
        Overview::build_from(samples, p)
    }

    /// [`build`](Self::build) over any [`Samples`]: the same overview, reading the audio in
    /// windows as it goes.
    pub fn build_from<S: Samples + ?Sized>(samples: &S, p: &SpectrogramParams) -> Overview {
        let analysis = Analysis::new(p);
        let hop = analysis.hop() as i64;
        let bins = analysis.window.len() / 2 + 1;
        let blocks = analysis.grid_end(samples.len()) as usize / BLOCK_HOPS;
        let levels: Vec<Arc<Vec<u8>>> = (0..blocks.div_ceil(CHUNK_BLOCKS))
            .into_par_iter()
            .map_init(
                || analysis.analyser(),
                |analyser, chunk| {
                    let first_block = chunk * CHUNK_BLOCKS;
                    let mut levels = vec![0u8; chunk_blocks(blocks, chunk) * bins];
                    for (i, levels) in levels.chunks_mut(bins).enumerate() {
                        analyser.peaks.fill(0.0);
                        let first = ((first_block + i) * BLOCK_HOPS) as i64;
                        for g in first..first + BLOCK_HOPS as i64 {
                            analyser.add(samples, g * hop - hop / 2);
                        }
                        for (level, peak) in levels.iter_mut().zip(&analyser.peaks) {
                            *level = analysis.level(*peak);
                        }
                    }
                    Arc::new(levels)
                },
            )
            .collect();
        Overview {
            fft_len: p.fft_len(),
            floor_db: p.floor_db,
            ceil_db: p.ceil_db,
            window: p.window,
            frames: samples.len(),
            bins,
            levels,
            fresh: vec![true; blocks],
            near: vec![false; blocks],
        }
    }
}
