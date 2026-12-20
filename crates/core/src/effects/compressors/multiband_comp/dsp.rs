//! Four-band Linkwitz-Riley crossover network, per-band compressors, and output limiter DSP.

use super::super::common::{Envelope, Smooth, Split, compress_db, from_db, get, to_db};
use super::params::multiband;

struct BandComp {
    threshold: f64,
    ratio: f64,
    gain: f64,
    smooth: Smooth,
    active: bool,
}

/// Four LR4 bands (lower bands pass the upper crossovers' allpass so they sum flat), a
/// compressor per band (linked across channels), output gain, then the limiter: above its
/// threshold the level is held there, then the output is raised so the threshold lands on the
/// margin; Brickwall clamps every sample at the margin.
pub(super) struct MultibandCore {
    /// Per channel: splits [low, mid, high] and allpass compensation copies.
    splits: Vec<[Split; 3]>,
    /// Per channel: band 1 through mid+high allpass, band 2 through high allpass.
    comp1: Vec<[Split; 2]>,
    comp2: Vec<Split>,
    bands: [BandComp; 4],
    any_solo: bool,
    solo: [bool; 4],
    out_gain: f64,
    limit_on: bool,
    limit_threshold: f64,
    limit_margin: f64,
    limit_smooth: Smooth,
    limit_env: Envelope,
    brickwall: bool,
    scratch: Vec<[f64; 4]>,
}

impl MultibandCore {
    /// Construct the 4-band LR4 crossover network, phase-compensation allpasses, per-band compressors, and output limiter.
    pub(super) fn new(p: &[f64], channels: usize, rate: u32) -> MultibandCore {
        let r = f64::from(rate);
        let nyq = (0.45 * r).max(20.0);
        let low = get(p, multiband::LOW, 120.0).clamp(20.0, nyq);
        let mid = get(p, multiband::MID, 2000.0).clamp(low, nyq);
        let high = get(p, multiband::HIGH, 10000.0).clamp(mid, nyq);
        let band = |b: usize| {
            let at = multiband::BAND + b * multiband::STRIDE;
            BandComp {
                threshold: get(p, at, 0.0),
                gain: get(p, at + 1, 0.0),
                ratio: get(p, at + 2, 2.0).max(1.0),
                smooth: Smooth::new(get(p, at + 3, 10.0).max(0.0), get(p, at + 4, 100.0).max(0.0), r),
                active: get(p, at + 6, 0.0) < 0.5,
            }
        };
        let solo: [bool; 4] = std::array::from_fn(|b| get(p, multiband::BAND + b * multiband::STRIDE + 5, 0.0) >= 0.5);
        MultibandCore {
            splits: (0..channels).map(|_| [Split::new(low, r), Split::new(mid, r), Split::new(high, r)]).collect(),
            comp1: (0..channels).map(|_| [Split::new(mid, r), Split::new(high, r)]).collect(),
            comp2: (0..channels).map(|_| Split::new(high, r)).collect(),
            bands: [band(0), band(1), band(2), band(3)],
            any_solo: solo.iter().any(|s| *s),
            solo,
            out_gain: from_db(get(p, multiband::OUTPUT_GAIN, 0.0)),
            limit_on: get(p, multiband::LIMIT_BYPASS, 0.0) < 0.5,
            limit_threshold: get(p, multiband::LIMIT_THRESHOLD, 0.0),
            limit_margin: get(p, multiband::LIMIT_MARGIN, 0.0),
            limit_smooth: Smooth::new(get(p, multiband::LIMIT_ATTACK, 4.0).max(0.0), get(p, multiband::LIMIT_RELEASE, 500.0).max(0.0), r),
            limit_env: Envelope::new(0.0, get(p, multiband::LIMIT_RELEASE, 500.0).max(0.0), r),
            brickwall: get(p, multiband::BRICKWALL, 0.0) >= 0.5,
            scratch: vec![[0.0; 4]; channels],
        }
    }

    /// Split channels into 4 phase-aligned bands, compress each band, sum with solo/gain, and apply the output limiter.
    pub(super) fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let frames = input.first().map_or(0, |c| c.len());
        let chans = input.len().min(output.len()).min(self.splits.len());
        let ceiling = from_db(self.limit_margin);
        for f in 0..frames {
            // Split every channel into four bands.
            let mut peaks = [0.0f64; 4];
            for (c, inp) in input.iter().enumerate().take(chans) {
                let x = f64::from(inp[f]);
                let [s0, s1, s2] = &mut self.splits[c];
                let (b1, rest) = s0.tick(x);
                let (b2, rest) = s1.tick(rest);
                let (b3, b4) = s2.tick(rest);
                // Pass lower bands through upper crossovers' lp+hp sum (allpass) so all 4 bands share identical phase shift.
                let [c1a, c1b] = &mut self.comp1[c];
                let (l, h) = c1a.tick(b1);
                let (l, h2) = c1b.tick(l + h);
                let b1 = l + h2;
                let (l, h) = self.comp2[c].tick(b2);
                let b2 = l + h;
                let v = [b1, b2, b3, b4];
                for (p, s) in peaks.iter_mut().zip(v) {
                    *p = p.max(s.abs());
                }
                self.scratch[c] = v;
            }
            let mut gains = [1.0f64; 4];
            for ((g, band), pk) in gains.iter_mut().zip(self.bands.iter_mut()).zip(peaks) {
                let target = if band.active { compress_db(to_db(pk), band.threshold, band.ratio, 0.0) } else { 0.0 };
                let gr = band.smooth.step(target);
                *g = from_db(gr + if band.active { band.gain } else { 0.0 });
            }
            let mut sums = [0.0f64; 8];
            let mut level = 0.0f64;
            for (c, sum) in sums.iter_mut().enumerate().take(chans) {
                let v = self.scratch[c];
                let mut s = 0.0;
                for b in 0..4 {
                    if !self.any_solo || self.solo[b] {
                        s += v[b] * gains[b];
                    }
                }
                *sum = s * self.out_gain;
                level = level.max(sum.abs());
            }
            let mut lim = 1.0;
            if self.limit_on {
                let env = self.limit_env.step(level);
                let target = (self.limit_threshold - to_db(env)).min(0.0);
                lim = from_db(self.limit_smooth.step(target) + self.limit_margin - self.limit_threshold);
            }
            for c in 0..chans {
                let s = if c < sums.len() { sums[c] } else { 0.0 };
                let mut y = s * lim;
                if self.brickwall {
                    y = y.clamp(-ceiling, ceiling);
                }
                output[c][f] = y as f32;
            }
        }
    }

    /// Reset all crossover/allpass biquads, band gain smoothers, and the output limiter state.
    pub(super) fn clear(&mut self) {
        for s in self.splits.iter_mut().flatten().chain(self.comp1.iter_mut().flatten()).chain(self.comp2.iter_mut()) {
            s.clear();
        }
        for b in &mut self.bands {
            b.smooth.g = 0.0;
        }
        self.limit_smooth.g = 0.0;
        self.limit_env.e = 0.0;
    }
}
