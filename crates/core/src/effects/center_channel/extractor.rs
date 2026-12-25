use std::collections::VecDeque;
use std::f64::consts::PI;
use std::sync::Arc;

use rustfft::num_complex::Complex64;
use rustfft::{Fft, FftPlanner};

use super::super::compressors::Latent;
use super::params::*;

/// How far the output window may lift the ends of a block.
const MAX_LIFT: f64 = 50.0;

/// How a bin's center share is worked out.
struct Rule {
    /// What the left and right bins are multiplied by before they are compared.
    left: Vec<Complex64>,
    right: Vec<Complex64>,
    /// The bins inside the frequency range.
    range: std::ops::RangeInclusive<usize>,
    amp_disc: f64,
    amp_width: f64,
    /// The phase difference (radians) at which nothing is center, and the curve's exponent.
    phase_reach: f64,
    phase_power: f64,
}

impl Rule {
    fn new(p: &[f64], size: usize, rate: f64) -> Rule {
        let get = |i: usize| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
        let (phase, pan, delay) = match get(EXTRACT).round().max(0.0) as usize {
            0 => (0.0, 0.0, 0.0),
            1 => (0.0, -1.0, 0.0),
            2 => (0.0, 1.0, 0.0),
            3 => (PI, 0.0, 0.0),
            _ => (get(PHASE).to_radians(), get(PAN) / 100.0, get(DELAY) * 0.001),
        };
        // A source panned to `pan` with constant power: undo its level in each channel.
        let angle = (pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
        let bins = size / 2 + 1;
        let hz = |k: usize| k as f64 * rate / size as f64;
        let (start, end) = range_hz(p);
        let bleed = get(BLEED).clamp(0.0, 100.0);
        // Fitted to independent noise at Crossover Bleed 50 to 100 (see the module's notes).
        let reach = get(PHASE_DISCRIMINATION) / 5.0 * (25.0 + 1.45 * (100.0 - bleed.max(50.0)));
        Rule {
            left: vec![Complex64::new(angle.sin(), 0.0); bins],
            right: (0..bins).map(|k| Complex64::from_polar(angle.cos(), phase + 2.0 * PI * hz(k) * delay)).collect(),
            range: (start * size as f64 / rate).ceil().max(0.0) as usize..=(end * size as f64 / rate).floor().max(0.0) as usize,
            amp_disc: get(AMP_DISCRIMINATION).max(0.0),
            amp_width: get(AMP_BANDWIDTH).max(1e-3),
            phase_reach: reach.clamp(1.0, 180.0).to_radians(),
            phase_power: (bleed / 50.0).min(1.0),
        }
    }

    /// Bin `k`'s center share, 0 to 1.
    fn share(&self, k: usize, l: Complex64, r: Complex64) -> f64 {
        if !self.range.contains(&k) {
            return 0.0;
        }
        let (l, r) = (l * self.left[k], r * self.right[k]);
        let apart = (10.0 * ((l.norm_sqr() + 1e-30) / (r.norm_sqr() + 1e-30)).log10()).abs();
        let by_level = (1.0 - (apart - self.amp_disc) / self.amp_width).clamp(0.0, 1.0);
        if by_level <= 0.0 || self.phase_power <= 0.0 {
            return by_level;
        }
        let turn = (l * r.conj()).arg().abs() / self.phase_reach;
        by_level * (0.5 + 0.5 * (PI * turn.min(1.0)).cos()).powf(self.phase_power)
    }
}

/// The running effect: overlapping blocks of the two channels, transformed together as one
/// complex signal (left real, right imaginary), since each bin's gain is the same for both.
pub(super) struct Extractor {
    channels: usize,
    size: usize,
    hop: usize,
    block: usize,
    rule: Rule,
    center: f64,
    side: f64,
    /// What a bin's center share keeps from one block to the next.
    keep: f64,
    window: Vec<f64>,
    output: Vec<f64>,
    fwd: Arc<dyn Fft<f64>>,
    inv: Arc<dyn Fft<f64>>,
    buf: Vec<Complex64>,
    scratch: Vec<Complex64>,
    shares: Vec<f64>,
    /// The last `block` input frames, and the output still being added up.
    recent: VecDeque<Complex64>,
    sum: VecDeque<Complex64>,
    since: usize,
}

impl Extractor {
    pub(super) fn new(p: &[f64], channels: usize, rate: u32) -> Extractor {
        let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let rate = f64::from(rate.max(1));
        let size = 512usize << (get(FFT_SIZE, 4.0).round().max(0.0) as usize).min(FFT_SIZES.len() - 1);
        let overlays = (get(OVERLAYS, 4.0).round() as usize).clamp(2, 12);
        let hop = ((size as f64 * get(WINDOW_WIDTH, 100.0).clamp(1.0, 100.0) / 100.0 / overlays as f64).round() as usize).clamp(1, size / overlays);
        let block = hop * overlays;
        let turn = |n: usize| 2.0 * PI * n as f64 / block as f64;
        let window: Vec<f64> =
            (0..block).map(|n| 0.35875 - 0.48829 * turn(n).cos() + 0.14128 * (2.0 * turn(n)).cos() - 0.01168 * (3.0 * turn(n)).cos()).collect();
        // The two windows together make a Hann window cubed, fitted to Audition's output.
        let mut output: Vec<f64> = (0..block).map(|n| ((0.5 - 0.5 * turn(n).cos()).powi(3) / window[n].max(1e-9)).min(MAX_LIFT)).collect();
        // Overlapping blocks add up to the input.
        let total: Vec<f64> = (0..hop).map(|at| (0..overlays).map(|k| window[at + k * hop] * output[at + k * hop]).sum()).collect();
        for (n, v) in output.iter_mut().enumerate() {
            *v /= total[n % hop].max(1e-9) * size as f64;
        }
        let mut planner = FftPlanner::<f64>::new();
        let fwd = planner.plan_fft_forward(size);
        let inv = planner.plan_fft_inverse(size);
        let scratch = fwd.get_inplace_scratch_len().max(inv.get_inplace_scratch_len());
        let zero = Complex64::new(0.0, 0.0);
        let decay = get(DECAY, 0.0) * 0.001 * rate;
        let zeros = |n: usize| -> VecDeque<Complex64> { std::iter::repeat_n(zero, n).collect() };
        Extractor {
            channels,
            rule: Rule::new(p, size, rate),
            center: 10f64.powf(get(CENTER_DB, 0.0) / 20.0),
            side: 10f64.powf(get(SIDE_DB, 0.0) / 20.0),
            keep: if decay > 0.0 { 10f64.powf(-3.0 * hop as f64 / decay) } else { 0.0 },
            window,
            output,
            fwd,
            inv,
            buf: vec![zero; size],
            scratch: vec![zero; scratch],
            shares: vec![0.0; size / 2 + 1],
            recent: zeros(block),
            sum: zeros(block),
            since: 0,
            size,
            hop,
            block,
        }
    }

    /// Transform the last `block` frames, set each bin's level and add the result to the output.
    fn transform(&mut self) {
        for (b, (x, w)) in self.buf.iter_mut().zip(self.recent.iter().zip(&self.window)) {
            *b = x * *w;
        }
        for b in &mut self.buf[self.block..] {
            *b = Complex64::new(0.0, 0.0);
        }
        self.fwd.process_with_scratch(&mut self.buf, &mut self.scratch);
        let n = self.size;
        for k in 0..=n / 2 {
            let (a, b) = (self.buf[k], self.buf[(n - k) % n].conj());
            // Left is the even part, right the odd one over i.
            let (l, r) = ((a + b) * 0.5, (a - b) * Complex64::new(0.0, -0.5));
            let share = self.rule.share(k, l, r).max(self.shares[k] * self.keep);
            self.shares[k] = share;
            let gain = (share * self.center).max((1.0 - share) * self.side);
            self.buf[k] *= gain;
            if k > 0 && k < n / 2 {
                self.buf[n - k] *= gain;
            }
        }
        self.inv.process_with_scratch(&mut self.buf, &mut self.scratch);
        for (s, (b, w)) in self.sum.iter_mut().zip(self.buf.iter().zip(&self.output)) {
            *s += b * *w;
        }
    }
}

impl Latent for Extractor {
    fn latency(&self) -> usize {
        if self.channels == 2 { self.block } else { 0 }
    }
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let ([left, right], [out_l, out_r]) = (input, &mut *output) else {
            // The center is what two channels share: any other count passes through.
            for (i, o) in input.iter().zip(output.iter_mut()) {
                let n = o.len().min(i.len());
                o[..n].copy_from_slice(&i[..n]);
            }
            return;
        };
        let clean = |v: f32| if v.is_finite() { f64::from(v) } else { 0.0 };
        for (((l, r), ol), or) in left.iter().zip(right.iter()).zip(out_l.iter_mut()).zip(out_r.iter_mut()) {
            self.recent.pop_front();
            self.recent.push_back(Complex64::new(clean(*l), clean(*r)));
            let done = self.sum.pop_front().unwrap_or_default();
            self.sum.push_back(Complex64::new(0.0, 0.0));
            (*ol, *or) = (done.re as f32, done.im as f32);
            self.since += 1;
            if self.since == self.hop {
                self.since = 0;
                self.transform();
            }
        }
    }
    fn clear(&mut self) {
        let zero = Complex64::new(0.0, 0.0);
        self.recent.iter_mut().chain(self.sum.iter_mut()).for_each(|v| *v = zero);
        self.shares.iter_mut().for_each(|v| *v = 0.0);
        self.since = 0;
    }
}
