//! Graphic Phase Shifter, as Audition's: a phase curve drawn over frequency, applied as a
//! zero-delay linear filter. Controls and preset curves were measured in Audition 2025
//! (2026-12-11) by running each preset over an impulse.
//!
//! Measured behaviour, which this reproduces to the 24-bit output's rounding:
//! - The filter is an FIR with FFT Size / 4 taps, centred so it adds no delay. Its spectrum is
//!   the curve's phase on each bin, unit magnitude, with the DC and Nyquist bins left at 0 degrees;
//!   the taps are then shaped by a Hann window across the whole length.
//! - Between points the phase is interpolated in a straight line over log frequency
//!   (Logarithmic scale) or frequency (Linear scale), and held flat past the first and last.
//! - Spline Curves smooths the points as an approximating uniform cubic B-spline in the same
//!   (frequency, phase) plane, with each end point doubled; the curve need not pass through the
//!   inner points.
//! - Channel picks Both, Left or Right; the other channel passes unchanged.

use std::collections::VecDeque;
use std::f64::consts::PI;
use std::io;
use std::sync::Arc;

use rustfft::num_complex::Complex64;
use rustfft::{Fft, FftPlanner};

use super::compressors::{Ahead, Latent, Live};
use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub const SCALE: usize = 0;
pub const RANGE: usize = 1;
pub const CHANNEL: usize = 2;
pub const FFT_SIZE: usize = 3;
pub const SPLINE: usize = 4;
pub const COUNT: usize = 5;
/// Point `n` (0-based) is at `POINTS + 2 n` (Hz) and `POINTS + 2 n + 1` (degrees).
pub const POINTS: usize = 6;
pub const MAX_POINTS: usize = 32;
pub const FFT_SIZES: [f64; 4] = [4096.0, 8192.0, 16384.0, 32768.0];

pub struct GraphicPhaseShifter;

static PARAMS: [ParamDesc; 70] = [
    ParamDesc::choice("scale", "Frequency Scale", &["Linear", "Logarithmic"], 1),
    ParamDesc::choice("range", "Range", &["180°", "360°"], 0),
    ParamDesc::choice("channel", "Channel", &["Both", "Left", "Right"], 0),
    ParamDesc::choice("fft_size", "FFT Size", &["4096", "8192", "16384", "32768"], 0),
    ParamDesc::choice("spline", "Spline Curves", &["Off", "On"], 0),
    ParamDesc::number("points", "Points", 2.0, 32.0, 2.0, ""),
    ParamDesc::frequency("p1_hz", "Point 1 Frequency", 0.0, 24000.0, 20.0),
    ParamDesc::number("p1_deg", "Point 1 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p2_hz", "Point 2 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p2_deg", "Point 2 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p3_hz", "Point 3 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p3_deg", "Point 3 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p4_hz", "Point 4 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p4_deg", "Point 4 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p5_hz", "Point 5 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p5_deg", "Point 5 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p6_hz", "Point 6 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p6_deg", "Point 6 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p7_hz", "Point 7 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p7_deg", "Point 7 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p8_hz", "Point 8 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p8_deg", "Point 8 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p9_hz", "Point 9 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p9_deg", "Point 9 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p10_hz", "Point 10 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p10_deg", "Point 10 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p11_hz", "Point 11 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p11_deg", "Point 11 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p12_hz", "Point 12 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p12_deg", "Point 12 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p13_hz", "Point 13 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p13_deg", "Point 13 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p14_hz", "Point 14 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p14_deg", "Point 14 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p15_hz", "Point 15 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p15_deg", "Point 15 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p16_hz", "Point 16 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p16_deg", "Point 16 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p17_hz", "Point 17 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p17_deg", "Point 17 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p18_hz", "Point 18 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p18_deg", "Point 18 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p19_hz", "Point 19 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p19_deg", "Point 19 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p20_hz", "Point 20 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p20_deg", "Point 20 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p21_hz", "Point 21 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p21_deg", "Point 21 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p22_hz", "Point 22 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p22_deg", "Point 22 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p23_hz", "Point 23 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p23_deg", "Point 23 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p24_hz", "Point 24 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p24_deg", "Point 24 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p25_hz", "Point 25 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p25_deg", "Point 25 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p26_hz", "Point 26 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p26_deg", "Point 26 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p27_hz", "Point 27 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p27_deg", "Point 27 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p28_hz", "Point 28 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p28_deg", "Point 28 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p29_hz", "Point 29 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p29_deg", "Point 29 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p30_hz", "Point 30 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p30_deg", "Point 30 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p31_hz", "Point 31 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p31_deg", "Point 31 Phase", -360.0, 360.0, 0.0, "°"),
    ParamDesc::frequency("p32_hz", "Point 32 Frequency", 0.0, 24000.0, 24000.0),
    ParamDesc::number("p32_deg", "Point 32 Phase", -360.0, 360.0, 0.0, "°"),
];

/// The points as (Hz, degrees), in order.
pub fn points(p: &[f64]) -> Vec<(f64, f64)> {
    let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
    let n = (get(COUNT, 2.0).round() as usize).clamp(2, MAX_POINTS);
    (0..n).map(|k| (get(POINTS + 2 * k, 0.0).max(0.0), get(POINTS + 2 * k + 1, 0.0).clamp(-360.0, 360.0))).collect()
}

/// Precomputed phase curve for fast repeated evaluation (such as drawing the dialog graph).
pub struct PhaseCurve {
    log: bool,
    sorted: Vec<(f64, f64)>,
}

impl PhaseCurve {
    pub fn from_params(p: &[f64]) -> PhaseCurve {
        let log = p.get(SCALE).copied().unwrap_or(1.0) >= 0.5;
        let spline = p.get(SPLINE).copied().unwrap_or(0.0) >= 0.5;
        let x = |f: f64| if log { f.max(1e-3).log10() } else { f };
        let pts: Vec<(f64, f64)> = points(p).into_iter().map(|(f, d)| (x(f), d)).collect();
        let mut sorted = if spline { bspline(&pts) } else { pts };
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
        PhaseCurve { log, sorted }
    }

    pub fn at(&self, hz: f64) -> f64 {
        let x = if self.log { hz.max(1e-3).log10() } else { hz };
        interp(&self.sorted, x)
    }
}

/// The curve's phase in degrees at each of `freqs` (Hz).
pub fn phase_at(p: &[f64], freqs: &[f64]) -> Vec<f64> {
    let curve = PhaseCurve::from_params(p);
    freqs.iter().map(|&f| curve.at(f)).collect()
}

/// Linear interpolation along `pts` (sorted by x), flat past both ends.
fn interp(pts: &[(f64, f64)], x: f64) -> f64 {
    let (Some(first), Some(last)) = (pts.first(), pts.last()) else { return 0.0 };
    if x <= first.0 {
        return first.1;
    }
    if x >= last.0 {
        return last.1;
    }
    let i = pts.partition_point(|p| p.0 <= x).max(1);
    let (a, b) = (pts[i - 1], pts[i]);
    if b.0 - a.0 <= 0.0 { b.1 } else { a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0) }
}

/// Samples per B-spline segment.
const SPLINE_STEPS: usize = 64;

/// A uniform cubic B-spline through control points `pts`, each end doubled, sampled densely.
fn bspline(pts: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else { return Vec::new() };
    let mut c = Vec::with_capacity(pts.len() + 2);
    c.push(first);
    c.extend_from_slice(pts);
    c.push(last);
    let mut out = Vec::with_capacity(c.len() * SPLINE_STEPS);
    for w in c.windows(4) {
        for s in 0..SPLINE_STEPS {
            let t = s as f64 / SPLINE_STEPS as f64;
            let b = [
                (1.0 - t).powi(3) / 6.0,
                (3.0 * t.powi(3) - 6.0 * t * t + 4.0) / 6.0,
                (-3.0 * t.powi(3) + 3.0 * t * t + 3.0 * t + 1.0) / 6.0,
                t.powi(3) / 6.0,
            ];
            let x = (0..4).map(|k| b[k] * w[k].0).sum();
            let y = (0..4).map(|k| b[k] * w[k].1).sum();
            out.push((x, y));
        }
    }
    out.push(last);
    out
}

/// The FIR taps (FFT Size / 4 of them, centre at the middle) for these settings at `rate`.
pub fn taps(p: &[f64], rate: f64) -> Vec<f64> {
    let size = FFT_SIZES[(p.get(FFT_SIZE).copied().unwrap_or(0.0).round() as usize).min(3)] as usize;
    let m = size / 4;
    let freqs: Vec<f64> = (0..=m / 2).map(|k| k as f64 * rate / m as f64).collect();
    let phase = phase_at(p, &freqs);
    let mut spec: Vec<Complex64> = (0..m)
        .map(|k| {
            let j = if k <= m / 2 { k } else { m - k };
            if j == 0 || j == m / 2 {
                return Complex64::new(1.0, 0.0);
            }
            let ph = phase[j].to_radians();
            Complex64::new(ph.cos(), if k <= m / 2 { ph.sin() } else { -ph.sin() })
        })
        .collect();
    FftPlanner::<f64>::new().plan_fft_inverse(m).process(&mut spec);
    (0..m)
        .map(|i| {
            let n = i as f64 - (m / 2) as f64;
            let w = 0.5 + 0.5 * (PI * n / (m as f64 / 2.0)).cos();
            spec[(i + m - m / 2) % m].re / m as f64 * w
        })
        .collect()
}

/// Which channels the filter runs on, for `channels` slices whose document indices are `doc`.
fn chosen(p: &[f64], doc: &[usize]) -> Vec<bool> {
    let pick = p.get(CHANNEL).copied().unwrap_or(0.0).round() as usize;
    doc.iter().map(|&c| pick == 0 || (pick == 1 && c == 0) || (pick == 2 && c == 1)).collect()
}

/// An overlap-add FFT convolver with blocks as long as the filter. Latency: block + half the taps.
struct Shifter {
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
    fn new(p: &[f64], on: Vec<bool>, rate: u32) -> Shifter {
        let h = taps(p, f64::from(rate.max(1)));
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
        let frames = input.first().map_or(0, |c| c.len());
        let chans = input.len().min(output.len()).min(self.on.len());
        for f in 0..frames {
            for c in 0..chans {
                let raw = f64::from(input[c][f]);
                self.ins[c].push(if raw.is_finite() { raw } else { 0.0 });
                if self.ins[c].len() == self.m {
                    self.block(c);
                }
                output[c][f] = self.outs[c].pop_front().unwrap_or(0.0);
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

impl Effect for GraphicPhaseShifter {
    fn id(&self) -> &'static str {
        "graphic_phase_shifter"
    }
    fn name(&self) -> &'static str {
        "Graphic Phase Shifter"
    }
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        let on = chosen(p, &ctx.channels);
        Ok(Some(Box::new(Ahead::new(ctx, Box::new(Shifter::new(p, on, ctx.sample_rate))))))
    }
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        let doc: Vec<usize> = (0..channels).collect();
        Ok(Some(Box::new(Live(Box::new(Shifter::new(p, chosen(p, &doc), rate))))))
    }
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Graphic Phase Shifter runs through Effect::begin"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(scale: f64, fft: f64, pts: &[(f64, f64)]) -> Vec<f64> {
        let mut p: Vec<f64> = PARAMS.iter().map(|d| d.default).collect();
        p[SCALE] = scale;
        p[FFT_SIZE] = fft;
        p[COUNT] = pts.len() as f64;
        for (k, (f, d)) in pts.iter().enumerate() {
            p[POINTS + 2 * k] = *f;
            p[POINTS + 2 * k + 1] = *d;
        }
        p
    }

    /// Audition's "+90 Degrees" (FFT 16384): 4096 Hann-windowed taps, a 1/(pi n) Hilbert kernel
    /// on odd taps, and 1/2048 on even ones from the untouched DC and Nyquist bins.
    #[test]
    fn plus_ninety_matches_auditions_taps() {
        let h = taps(&params(1.0, 2.0, &[(20.0, 90.0), (24_000.0, 90.0)]), 48_000.0);
        assert_eq!(h.len(), 4096);
        assert!((h[2048 + 1] + std::f64::consts::FRAC_2_PI).abs() < 1e-5, "{}", h[2049]);
        assert!((h[2048 + 3] + std::f64::consts::FRAC_2_PI / 3.0).abs() < 1e-5, "{}", h[2051]);
        assert!((h[2048] - 1.0 / 2048.0).abs() < 1e-6, "{}", h[2048]);
    }

    /// "Mess with the Phase": straight lines over log frequency between the points.
    #[test]
    fn log_scale_interpolates_over_log_frequency() {
        let p = params(1.0, 3.0, &[(23.414, 360.0), (100.737, -360.0), (810.586, 360.0)]);
        let ph = phase_at(&p, &[10.0, 23.414, (23.414f64 * 100.737).sqrt(), 100.737, 20_000.0]);
        assert_eq!((ph[0], ph[1]), (360.0, 360.0));
        assert!(ph[2].abs() < 1e-9 && (ph[3] + 360.0).abs() < 1e-9 && (ph[4] - 360.0).abs() < 1e-9, "{ph:?}");
    }

    /// The B-spline approximates its inner points: a lone peak does not reach them.
    #[test]
    fn spline_curves_round_off_the_points() {
        let mut p = params(1.0, 0.0, &[(20.0, 0.0), (1000.0, 180.0), (24_000.0, 0.0)]);
        p[SPLINE] = 1.0;
        let ph = phase_at(&p, &[20.0, 1000.0, 24_000.0]);
        // The doubled end point pulls the start a sixth of the way toward its neighbour, as in
        // Audition (its first sample is (5 P0 + P1) / 6).
        assert!((ph[0] - 30.0).abs() < 1e-9 && ph[1] > 60.0 && ph[1] < 180.0 && ph[2].abs() < 1e-9, "{ph:?}");
    }

    /// An impulse comes out as the taps, centred on it, once the latency is taken off.
    #[test]
    fn the_stream_applies_the_taps_with_its_latency() {
        let p = params(1.0, 0.0, &[(20.0, 90.0), (24_000.0, 90.0)]);
        let h = taps(&p, 48_000.0);
        let mut s = Shifter::new(&p, vec![true, false], 48_000);
        let lat = s.latency();
        let n = 6000;
        let mut x = vec![0.0f32; n];
        x[1000] = 1.0;
        let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
        s.run(&[&x, &x], &mut [&mut l, &mut r]);
        for k in 0..h.len() {
            let at = 1000 + lat - h.len() / 2 + k;
            assert!((f64::from(l[at]) - h[k]).abs() < 1e-6, "tap {k}");
        }
        assert_eq!(r[1000 + lat], 1.0);
    }
}
