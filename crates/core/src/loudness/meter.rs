use soundcraft_dsp::meter::LoudnessMeter;

/// Tech 3342: of the short-term readings, drop those under -70 LUFS, then those more than 20 LU
/// under the mean power of what is left; the range is the 95th minus the 10th percentile (by
/// linear interpolation between neighbours).
pub fn range_of(short_term: &[f32]) -> f64 {
    let power = |l: f32| 10f64.powf((f64::from(l) + 0.691) / 10.0);
    let mean_lufs = |v: &[f32]| -0.691 + 10.0 * (v.iter().map(|l| power(*l)).sum::<f64>() / v.len() as f64).log10();
    let above: Vec<f32> = short_term.iter().copied().filter(|l| *l > -70.0).collect();
    if above.is_empty() {
        return 0.0;
    }
    let gate = mean_lufs(&above) - 20.0;
    let mut kept: Vec<f32> = above.into_iter().filter(|l| f64::from(*l) > gate).collect();
    if kept.is_empty() {
        return 0.0;
    }
    kept.sort_by(f32::total_cmp);
    let at = |p: f64| {
        let x = p * (kept.len() - 1) as f64;
        let (i, frac) = (x.floor() as usize, x.fract());
        let a = f64::from(kept[i]);
        let b = f64::from(kept[(i + 1).min(kept.len() - 1)]);
        a + (b - a) * frac
    };
    at(0.95) - at(0.10)
}

/// A [`LoudnessMeter`] fed one 100 ms block at a time, so a short-term (3 s) reading can be taken
/// after each block once 3 s have been measured. [`measure`](super::measure::measure) and the Episode Check
/// loudness drift scan share it.
pub(crate) struct BlockMeter {
    pub(crate) meter: LoudnessMeter,
    block: usize,
    blocks: usize,
}

impl BlockMeter {
    pub(crate) fn new(rate: u32, channels: usize) -> BlockMeter {
        let rate = rate.max(1);
        BlockMeter { meter: LoudnessMeter::new(rate as f32, channels.max(1)), block: ((f64::from(rate) * 0.1).round() as usize).max(1), blocks: 0 }
    }

    /// Frames in a full block.
    pub(crate) fn block(&self) -> usize {
        self.block
    }

    /// Feed `got` frames of `planar`; after a full block with 3 s measured, the short-term LUFS.
    pub(crate) fn process(&mut self, planar: &[Vec<f32>], got: usize) -> Option<f32> {
        self.meter.process(planar, got);
        if got == self.block {
            self.blocks += 1;
            if self.blocks >= 30 {
                return Some(self.meter.short_term_lufs());
            }
        }
        None
    }
}
