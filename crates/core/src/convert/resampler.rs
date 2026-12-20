//! Windowed-sinc streaming resampler (Kaiser window, tabulated polyphase kernel).

use std::sync::Arc;

use super::settings::Quality;

/// Zeroth-order modified Bessel function, for the Kaiser window.
fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term, q) = (1.0, 1.0, x * x / 4.0);
    for k in 1..60 {
        term *= q / (f64::from(k) * f64::from(k));
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    sum
}

/// The windowed-sinc coefficients for every tabulated fractional offset.
pub(super) struct Table {
    /// Taps on each side of the centre: a row covers input offsets `-half+1 ..= half`.
    half: usize,
    phases: usize,
    /// `(phases + 1)` rows of `2 * half` coefficients; row `q` is for a fractional offset of `q / phases`.
    rows: Vec<f32>,
}

impl Table {
    pub(super) fn new(in_rate: u64, out_rate: u64, q: Quality) -> Table {
        let lower = (out_rate as f64 / in_rate as f64).min(1.0);
        let fc = lower * q.rolloff();
        let reach = q.lobes() / fc;
        let half = reach.ceil() as usize;
        let taps = 2 * half;
        // Very low cutoffs mean very long rows: fewer phases keep the table bounded (~16 MB).
        let phases = q.phases().min((4_000_000 / taps).max(32));
        let beta = q.beta();
        let norm = bessel_i0(beta);
        let mut rows = vec![0f32; (phases + 1) * taps];
        for p in 0..=phases {
            let frac = p as f64 / phases as f64;
            let row = &mut rows[p * taps..(p + 1) * taps];
            let mut sum = 0.0;
            let mut vals = vec![0.0f64; taps];
            for (j, v) in vals.iter_mut().enumerate() {
                let x = (j as f64 - (half as f64 - 1.0)) - frac;
                let win = if x.abs() < reach { bessel_i0(beta * (1.0 - (x / reach).powi(2)).sqrt()) / norm } else { 0.0 };
                let arg = std::f64::consts::PI * fc * x;
                let sinc = if arg.abs() < 1e-12 { 1.0 } else { arg.sin() / arg };
                *v = fc * sinc * win;
                sum += *v;
            }
            for (r, v) in row.iter_mut().zip(&vals) {
                *r = (v / sum) as f32;
            }
        }
        Table { half, phases, rows }
    }
}

/// One channel's streaming resampler.
pub(super) struct Resampler {
    table: Arc<Table>,
    in_rate: u64,
    out_rate: u64,
    in_len: u64,
    out_len: u64,
    /// Input frames kept: frame `base + k` is `hist[k]`.
    hist: Vec<f32>,
    base: i64,
    next: u64,
}

impl Resampler {
    pub(super) fn new(table: Arc<Table>, in_rate: u64, out_rate: u64, in_len: u64, out_len: u64) -> Resampler {
        Resampler { table, in_rate, out_rate, in_len, out_len, hist: Vec::new(), base: 0, next: 0 }
    }

    /// Feed `input` and append every output frame that is now fully determined. With `last`, the
    /// input is over: the rest of the output is made with silence beyond the end.
    pub(super) fn process(&mut self, input: &[f32], last: bool, out: &mut Vec<f32>) {
        self.hist.extend_from_slice(input);
        let (half, taps, phases) = (self.table.half, 2 * self.table.half, self.table.phases);
        let end = self.base + self.hist.len() as i64;
        let mut coef = vec![0f32; taps];
        while self.next < self.out_len {
            let num = self.next * self.in_rate;
            let i0 = (num / self.out_rate) as i64;
            if !last && i0 + half as i64 >= end {
                break;
            }
            let rem = num % self.out_rate;
            let scaled = rem * phases as u64;
            let (q, w) = ((scaled / self.out_rate) as usize, (scaled % self.out_rate) as f32 / self.out_rate as f32);
            let r0 = &self.table.rows[q * taps..(q + 1) * taps];
            let r1 = &self.table.rows[(q + 1) * taps..(q + 2) * taps];
            for (c, (a, b)) in coef.iter_mut().zip(r0.iter().zip(r1)) {
                *c = a + (b - a) * w;
            }
            let lo = i0 - half as i64 + 1;
            let acc = if lo >= self.base && lo + taps as i64 <= end {
                let s = (lo - self.base) as usize;
                self.hist[s..s + taps].iter().zip(&coef).map(|(x, c)| x * c).sum::<f32>()
            } else {
                // Near the ends: frames outside the file are silence.
                let mut acc = 0.0;
                for (j, c) in coef.iter().enumerate() {
                    let idx = lo + j as i64;
                    if idx >= 0 && (idx as u64) < self.in_len && idx >= self.base {
                        acc += self.hist[(idx - self.base) as usize] * c;
                    }
                }
                acc
            };
            out.push(acc);
            self.next += 1;
        }
        // Drop the input no later output reaches.
        let keep_from = ((self.next * self.in_rate / self.out_rate) as i64 - half as i64 + 1).max(self.base);
        let drop = ((keep_from - self.base) as usize).min(self.hist.len());
        if drop > 0 {
            self.hist.drain(..drop);
            self.base += drop as i64;
        }
    }
}
