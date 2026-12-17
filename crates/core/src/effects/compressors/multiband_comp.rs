//! Four-band Linkwitz-Riley Multiband Compressor effect with output limiter.

use std::io;

use super::common::{Envelope, Smooth, Split, compress_db, from_db, get, to_db};
use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub mod multiband {
    pub const LOW: usize = 0;
    pub const MID: usize = 1;
    pub const HIGH: usize = 2;
    /// Band `b` (0..4) settings start at `BAND + b * STRIDE`: threshold, gain, ratio, attack,
    /// release, solo, bypass.
    pub const BAND: usize = 3;
    pub const STRIDE: usize = 7;
    pub const LIMIT_BYPASS: usize = 31;
    pub const LIMIT_THRESHOLD: usize = 32;
    pub const LIMIT_MARGIN: usize = 33;
    pub const LIMIT_ATTACK: usize = 34;
    pub const LIMIT_RELEASE: usize = 35;
    pub const OUTPUT_GAIN: usize = 36;
    pub const BRICKWALL: usize = 37;
    pub const SPECTRUM_INPUT: usize = 38;
    pub const LINK_BANDS: usize = 39;
}

macro_rules! band_params {
    ($t:literal, $g:literal, $r:literal, $a:literal, $rl:literal, $s:literal, $b:literal, $n:literal) => {
        [
            ParamDesc::db($t, concat!("Band ", $n, " Threshold"), -60.0, 0.0, 0.0),
            ParamDesc::db($g, concat!("Band ", $n, " Gain"), -18.0, 18.0, 0.0),
            ParamDesc::number($r, concat!("Band ", $n, " Ratio"), 1.0, 30.0, 2.0, "x:1"),
            ParamDesc::time($a, concat!("Band ", $n, " Attack"), 0.0, 500.0, 10.0, "ms"),
            ParamDesc::time($rl, concat!("Band ", $n, " Release"), 0.0, 5000.0, 100.0, "ms"),
            ParamDesc::choice($s, concat!("Band ", $n, " Solo"), &["off", "on"], 0),
            ParamDesc::choice($b, concat!("Band ", $n, " Bypass"), &["off", "on"], 0),
        ]
    };
}

static MULTIBAND_PARAMS: [ParamDesc; 40] = {
    const B1: [ParamDesc; 7] =
        band_params!("b1_threshold_db", "b1_gain_db", "b1_ratio", "b1_attack_ms", "b1_release_ms", "b1_solo", "b1_bypass", "1");
    const B2: [ParamDesc; 7] =
        band_params!("b2_threshold_db", "b2_gain_db", "b2_ratio", "b2_attack_ms", "b2_release_ms", "b2_solo", "b2_bypass", "2");
    const B3: [ParamDesc; 7] =
        band_params!("b3_threshold_db", "b3_gain_db", "b3_ratio", "b3_attack_ms", "b3_release_ms", "b3_solo", "b3_bypass", "3");
    const B4: [ParamDesc; 7] =
        band_params!("b4_threshold_db", "b4_gain_db", "b4_ratio", "b4_attack_ms", "b4_release_ms", "b4_solo", "b4_bypass", "4");
    let mut p = [ParamDesc::frequency("low_hz", "Crossover Low", 20.0, 22000.0, 120.0); 40];
    p[multiband::MID] = ParamDesc::frequency("mid_hz", "Crossover Mid", 20.0, 22000.0, 2000.0);
    p[multiband::HIGH] = ParamDesc::frequency("high_hz", "Crossover High", 20.0, 22000.0, 10000.0);
    let mut i = 0;
    while i < 7 {
        p[multiband::BAND + i] = B1[i];
        p[multiband::BAND + multiband::STRIDE + i] = B2[i];
        p[multiband::BAND + 2 * multiband::STRIDE + i] = B3[i];
        p[multiband::BAND + 3 * multiband::STRIDE + i] = B4[i];
        i += 1;
    }
    p[multiband::LIMIT_BYPASS] = ParamDesc::choice("limit_bypass", "Limiter Bypass", &["off", "on"], 0);
    p[multiband::LIMIT_THRESHOLD] = ParamDesc::db("limit_threshold_db", "Limiter Threshold", -60.0, 0.0, 0.0);
    p[multiband::LIMIT_MARGIN] = ParamDesc::db("limit_margin_db", "Limiter Margin", -60.0, 0.0, 0.0);
    p[multiband::LIMIT_ATTACK] = ParamDesc::time("limit_attack_ms", "Limiter Attack", 0.0, 500.0, 4.0, "ms");
    p[multiband::LIMIT_RELEASE] = ParamDesc::time("limit_release_ms", "Limiter Release", 0.0, 5000.0, 500.0, "ms");
    p[multiband::OUTPUT_GAIN] = ParamDesc::db("output_gain_db", "Output Gain", -18.0, 18.0, 0.0);
    p[multiband::BRICKWALL] = ParamDesc::choice("brickwall", "Brickwall Limiter", &["off", "on"], 0);
    p[multiband::SPECTRUM_INPUT] = ParamDesc::choice("spectrum_on_input", "Spectrum on Input", &["off", "on"], 0);
    p[multiband::LINK_BANDS] = ParamDesc::choice("link_bands", "Link Band Controls", &["off", "on"], 0);
    p
};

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
struct MultibandCore {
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
    fn new(p: &[f64], channels: usize, rate: u32) -> MultibandCore {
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
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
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
    fn clear(&mut self) {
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

struct MultibandRun(MultibandCore);

impl Run for MultibandRun {
    /// Process one offline chunk through the multiband compressor.
    fn process(&mut self, _f: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.0.run(input, output);
        Ok(())
    }
}

impl EffectStream for MultibandRun {
    /// Process one live Effects Rack audio block through the multiband compressor.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.0.run(input, output);
    }
    /// Clear all multiband crossover filters and dynamics states.
    fn reset(&mut self) {
        self.0.clear();
    }
}

pub struct MultibandCompressor;

impl Effect for MultibandCompressor {
    /// Return the stable effect identifier (`"multiband_compressor"`).
    fn id(&self) -> &'static str {
        "multiband_compressor"
    }
    /// Return the display name (`"Multiband Compressor"`).
    fn name(&self) -> &'static str {
        "Multiband Compressor"
    }
    /// Return the 40-parameter descriptor table for crossovers, 4 bands, and the output limiter.
    fn parameters(&self) -> &'static [ParamDesc] {
        &MULTIBAND_PARAMS
    }
    /// Start an offline Multiband Compressor run (up to 8 channels).
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        if ctx.channels.len() > 8 {
            return Err(io::Error::other("Multiband Compressor handles up to eight channels"));
        }
        Ok(Some(Box::new(MultibandRun(MultibandCore::new(p, ctx.channels.len(), ctx.sample_rate)))))
    }
    /// Create a real-time Effects Rack Multiband Compressor stream (up to 8 channels).
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if channels > 8 {
            return Err("Multiband Compressor handles up to eight channels".into());
        }
        Ok(Some(Box::new(MultibandRun(MultibandCore::new(p, channels, rate)))))
    }
    /// Reject stateless processing because crossover filters and band compressors retain state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Multiband Compressor runs through Effect::begin"))
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::*;

    #[test]
    fn multiband_at_unity_sums_back_to_the_input_spectrum() {
        let mut p: Vec<f64> = MULTIBAND_PARAMS.iter().map(|d| d.default).collect();
        for b in 0..4 {
            p[multiband::BAND + b * multiband::STRIDE + 2] = 1.0;
        }
        let mut core = MultibandCore::new(&p, 1, 48_000);
        let x: Vec<f32> = (0..48_000).map(|n| (0.5 * (2.0 * PI * 1000.0 * n as f64 / 48_000.0).sin()) as f32).collect();
        let mut y = vec![0.0f32; x.len()];
        core.run(&[&x], &mut [&mut y]);
        let rms = |v: &[f32]| (v.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
        let (a, b) = (rms(&x[24_000..]), rms(&y[24_000..]));
        assert!((to_db(b) - to_db(a)).abs() < 0.1, "{a} {b}");
    }
}
