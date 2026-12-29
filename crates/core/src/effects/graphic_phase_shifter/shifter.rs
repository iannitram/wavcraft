use std::collections::VecDeque;
use std::sync::Arc;

use rustfft::num_complex::Complex64;
use rustfft::{Fft, FftPlanner};

use super::super::compressors::Latent;
use super::curve::taps;
use super::params::CHANNEL;

/// Which channels the filter runs on, for `channels` slices whose document indices are `doc`.
pub(super) fn chosen(p: &[f64], doc: &[usize]) -> Vec<bool> {
    let pick = p.get(CHANNEL).copied().unwrap_or(0.0).round() as usize;
    doc.iter().map(|&c| pick == 0 || (pick == 1 && c == 0) || (pick == 2 && c == 1)).collect()
}

/// An overlap-add FFT convolver with blocks as long as the filter. Latency: block + half the taps.
pub(in crate::effects) struct Shifter {
    m: usize,
    on: Vec<bool>,
    spec: Vec<Complex64>,
    fwd: Arc<dyn Fft<f64>>,
    inv: Arc<dyn Fft<f64>>,
    buf: Vec<Complex64>,
    scratch: Vec<Complex64>,
    ins: Vec<Vec<f64>>,
    acc: Vec<Vec<f64>>,
    outs: Vec<VecDeque<f32>>,
}

impl Shifter {
    pub(super) fn new(p: &[f64], on: Vec<bool>, rate: u32) -> Shifter {
        Shifter::from_taps(&taps(p, f64::from(rate.max(1))), on)
    }

    /// A filter with the taps `h` (their centre is `h.len() / 2`) on the channels `on`.
    pub(in crate::effects) fn from_taps(h: &[f64], on: Vec<bool>) -> Shifter {
        let m = h.len();
        let n = 2 * m;
        let mut planner = FftPlanner::<f64>::new();
        let fwd = planner.plan_fft_forward(n);
        let inv = planner.plan_fft_inverse(n);
        let mut spec: Vec<Complex64> = (0..n).map(|i| Complex64::new(h.get(i).copied().unwrap_or(0.0), 0.0)).collect();
        fwd.process(&mut spec);
        let scratch_len = fwd.get_inplace_scratch_len().max(inv.get_inplace_scratch_len());
        let chans = on.len();
        Shifter {
            m,
            spec,
            fwd,
            inv,
            buf: vec![Complex64::new(0.0, 0.0); n],
            scratch: vec![Complex64::new(0.0, 0.0); scratch_len],
            ins: (0..chans).map(|_| Vec::with_capacity(m)).collect(),
            acc: vec![vec![0.0; n]; chans],
            outs: (0..chans).map(|_| primed(m, 2 * m)).collect(),
            on,
        }
    }

    /// Filter one full block on channel `c` and queue its finished samples.
    fn block(&mut self, c: usize) {
        let (m, n) = (self.m, 2 * self.m);
        if !self.on[c] {
            // Unchosen channels only take the same delay: the input lands where the filter's
            // centre tap would put it.
            for k in 0..m {
                self.acc[c][k + m / 2] += self.ins[c][k];
            }
        } else {
            for (k, b) in self.buf.iter_mut().enumerate() {
                *b = Complex64::new(self.ins[c].get(k).copied().unwrap_or(0.0), 0.0);
            }
            self.fwd.process_with_scratch(&mut self.buf, &mut self.scratch);
            for (b, s) in self.buf.iter_mut().zip(&self.spec) {
                *b *= *s;
            }
            self.inv.process_with_scratch(&mut self.buf, &mut self.scratch);
            for k in 0..n {
                self.acc[c][k] += self.buf[k].re / n as f64;
            }
        }
        for k in 0..m {
            self.outs[c].push_back(self.acc[c][k] as f32);
        }
        self.acc[c].copy_within(m..n, 0);
        self.acc[c][m..n].iter_mut().for_each(|v| *v = 0.0);
        self.ins[c].clear();
    }
}

/// A queue holding `zeros` zeros, with room for `capacity` samples.
fn primed(zeros: usize, capacity: usize) -> VecDeque<f32> {
    let mut q = VecDeque::with_capacity(capacity);
    q.extend(std::iter::repeat_n(0.0, zeros));
    q
}

impl Latent for Shifter {
    fn latency(&self) -> usize {
        self.m + self.m / 2
    }
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let chans = input.len().min(output.len()).min(self.on.len());
        let frames = input[..chans].iter().map(|c| c.len()).chain(output[..chans].iter().map(|c| c.len())).min().unwrap_or(0);
        for f in 0..frames {
            for c in 0..chans {
                let raw = f64::from(input[c].get(f).copied().unwrap_or(0.0));
                self.ins[c].push(if raw.is_finite() { raw } else { 0.0 });
                if self.ins[c].len() == self.m {
                    self.block(c);
                }
                if let Some(slot) = output[c].get_mut(f) {
                    *slot = self.outs[c].pop_front().unwrap_or(0.0);
                }
            }
        }
    }
    fn clear(&mut self) {
        let m = self.m;
        for c in 0..self.on.len() {
            self.ins[c].clear();
            self.acc[c].iter_mut().for_each(|v| *v = 0.0);
            self.outs[c].clear();
            self.outs[c].extend(std::iter::repeat_n(0.0, m));
        }
    }
}
