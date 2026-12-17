//! Scientific Filter, as Audition's: Bessel, Butterworth, Chebychev or Elliptical response,
//! LowPass, HighPass, BandPass or BandStop, set either by Order or by Transition Bandwidth with
//! Stop Attenuation and Pass Ripple, plus an output Gain. Controls, ranges and presets were read
//! from Audition 2025's dialog (2026-12-09).
//!
//! The design is the textbook one: an analog prototype low-pass at 1 rad/s (Butterworth poles
//! on the unit circle, Chebyshev type I poles on an ellipse, Bessel poles from the reverse Bessel
//! polynomial scaled to -3 dB at 1 rad/s), a frequency transform to the mode, the bilinear
//! transform with prewarped edges, then second-order sections. The Elliptical type uses the
//! Chebyshev poles (equal ripple in the pass band) without the stop-band zeros.
//!
//! With Transition Bandwidth the order is the smallest that reaches Stop Attenuation that far
//! past the edge with Pass Ripple in the pass band; band modes count both skirts, as Audition's
//! greyed Order field shows (twice the prototype order).

use std::f64::consts::PI;
use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub const TYPE: usize = 0;
pub const MODE: usize = 1;
pub const CUTOFF: usize = 2;
pub const HIGH_CUTOFF: usize = 3;
pub const BY_TRANSITION: usize = 4;
pub const ORDER: usize = 5;
pub const TRANSITION: usize = 6;
pub const STOP_ATTN: usize = 7;
pub const PASS_RIPPLE: usize = 8;
pub const GAIN: usize = 9;
/// Band modes' second transition, Audition's "High width": the skirt above High Cutoff.
pub const HIGH_WIDTH: usize = 10;

pub struct ScientificFilter;

static PARAMS: [ParamDesc; 11] = [
    ParamDesc::choice("type", "Type", &["Bessel", "Butterworth", "Chebychev", "Elliptical"], 0),
    ParamDesc::choice("mode", "Mode", &["LowPass", "HighPass", "BandPass", "BandStop"], 0),
    ParamDesc::frequency("cutoff_hz", "Cutoff", 1.0, 24000.0, 59.0),
    ParamDesc::frequency("high_cutoff_hz", "High Cutoff", 1.0, 24000.0, 61.0),
    ParamDesc::choice("by", "Set by", &["Order", "Transition Bandwidth"], 0),
    ParamDesc::number("order", "Order", 1.0, 80.0, 3.0, ""),
    ParamDesc::frequency("transition_hz", "Transition Bandwidth", 0.1, 10000.0, 7.37),
    ParamDesc::db("stop_attn_db", "Stop Attn", 1.0, 120.0, 10.0),
    ParamDesc::db("pass_ripple_db", "Pass ripple", 0.0, 6.0, 0.0),
    ParamDesc::db("gain_db", "Gain", -50.0, 50.0, 0.0),
    ParamDesc::frequency("high_width_hz", "High width", 0.1, 10000.0, 7.625),
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct C {
    re: f64,
    im: f64,
}

impl C {
    /// Construct a complex number `re + i * im` for pole-zero filter design.
    const fn new(re: f64, im: f64) -> C {
        C { re, im }
    }
    /// Return the complex sum `self + o`.
    fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
    /// Return the complex difference `self - o`.
    fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
    /// Return the complex product `self * o`.
    fn mul(self, o: C) -> C {
        C::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
    /// Return the complex quotient `self / o`, returning `0` if `o` has zero norm.
    fn div(self, o: C) -> C {
        let d = o.re * o.re + o.im * o.im;
        if d == 0.0 {
            return C::new(0.0, 0.0);
        }
        C::new((self.re * o.re + self.im * o.im) / d, (self.im * o.re - self.re * o.im) / d)
    }
    /// Scale both real and imaginary parts by the real factor `k`.
    fn scale(self, k: f64) -> C {
        C::new(self.re * k, self.im * k)
    }
    /// Return the Euclidean modulus `|self|`.
    fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    /// Return the principal complex square root with non-negative real part.
    fn sqrt(self) -> C {
        let r = self.abs();
        // Half-angle formula avoids polar atan2/sin/cos and preserves sign of im.
        let re = ((r + self.re) / 2.0).max(0.0).sqrt();
        let im = ((r - self.re) / 2.0).max(0.0).sqrt();
        C::new(re, if self.im < 0.0 { -im } else { im })
    }
}

/// Roots of the reverse Bessel polynomial of order `n`, by Durand-Kerner.
fn bessel_poles(n: usize) -> Vec<C> {
    // a_k = (2n - k)! / (2^(n-k) k! (n-k)!); a_n = 1 and a_k / a_(k+1) = (2n - k)(k + 1) / (2 (n - k)).
    let mut a = vec![0.0f64; n + 1];
    a[n] = 1.0;
    for k in (0..n).rev() {
        a[k] = a[k + 1] * ((2 * n - k) * (k + 1)) as f64 / (2 * (n - k)) as f64;
    }
    let eval = |z: C| {
        let mut acc = C::new(a[n], 0.0);
        for k in (0..n).rev() {
            acc = acc.mul(z).add(C::new(a[k], 0.0));
        }
        acc
    };
    let scale = a[0].powf(1.0 / n as f64);
    let mut roots: Vec<C> = (0..n).map(|k| C::new(0.4, 0.9).scale(scale).mul(C::new((k as f64).cos(), (k as f64).sin()))).collect();
    for _ in 0..500 {
        let mut moved = 0.0f64;
        for i in 0..n {
            let mut den = C::new(1.0, 0.0);
            for j in 0..n {
                if i != j {
                    den = den.mul(roots[i].sub(roots[j]));
                }
            }
            let step = eval(roots[i]).div(den);
            roots[i] = roots[i].sub(step);
            moved = moved.max(step.abs());
        }
        if moved < 1e-12 * scale {
            break;
        }
    }
    // Scale so that |H(j)| = 1/sqrt(2), H(s) = a0 / poly(s).
    let mag = |w: f64| a[0] / eval(C::new(0.0, w)).abs();
    let (mut lo, mut hi) = (1e-3f64, 1e3f64);
    for _ in 0..200 {
        let mid = (lo * hi).sqrt();
        if mag(mid) > std::f64::consts::FRAC_1_SQRT_2 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let w3 = (lo * hi).sqrt();
    roots.into_iter().map(|r| r.scale(1.0 / w3)).collect()
}

/// Compute left-half-plane analog Butterworth prototype poles of order `n` on the unit circle.
fn butter_poles(n: usize) -> Vec<C> {
    (0..n)
        .map(|k| {
            let t = PI * (2 * k + n + 1) as f64 / (2 * n) as f64;
            C::new(t.cos(), t.sin())
        })
        .collect()
}

/// Compute left-half-plane Chebyshev Type I prototype poles of order `n` with `ripple_db` passband ripple.
fn cheby_poles(n: usize, ripple_db: f64) -> Vec<C> {
    // Ripple factor epsilon and hyperbolic eccentricity mu place poles on an ellipse in the left half-plane.
    let eps = (10f64.powf(ripple_db.max(0.01) / 10.0) - 1.0).sqrt();
    let mu = (1.0 / eps).asinh() / n as f64;
    (0..n)
        .map(|k| {
            let t = PI * (2 * k + 1) as f64 / (2 * n) as f64;
            C::new(-mu.sinh() * t.sin(), mu.cosh() * t.cos())
        })
        .collect()
}

/// The prototype order for a transition: `ratio` is the stop edge over the pass edge in the
/// prototype's frequency (above 1).
fn order_for(kind: usize, ratio: f64, stop_db: f64, ripple_db: f64) -> usize {
    let ratio = ratio.max(1.0001);
    let ap = ripple_db.max(0.01);
    let d = ((10f64.powf(stop_db / 10.0) - 1.0) / (10f64.powf(ap / 10.0) - 1.0)).max(1.0001);
    let n = match kind {
        2 | 3 => d.sqrt().acosh() / ratio.acosh(),
        _ => d.log10() / (2.0 * ratio.log10()),
    };
    (n.ceil() as usize).max(1)
}

#[derive(Clone, Copy, Default)]
struct Sos {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Sos {
    /// Advance one sample through this transposed Direct Form II second-order section.
    fn tick(&mut self, x: f64) -> f64 {
        // Transposed Direct Form II minimizes internal overflow and roundoff noise in high-order cascades.
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// Split roots into conjugate pairs and reals, returning quadratic factors (1, -2re, |r|^2) or
/// (1, -(r1 + r2), r1 r2); a lone real gives (1, -r, 0).
fn quadratics(roots: &[C]) -> Vec<[f64; 3]> {
    let mut complex: Vec<C> = roots.iter().copied().filter(|r| r.im > 1e-9).collect();
    complex.sort_by(|a, b| a.re.total_cmp(&b.re));
    let mut reals: Vec<f64> = roots.iter().filter(|r| r.im.abs() <= 1e-9).map(|r| r.re).collect();
    reals.sort_by(f64::total_cmp);
    let mut out: Vec<[f64; 3]> = complex.iter().map(|r| [1.0, -2.0 * r.re, r.re * r.re + r.im * r.im]).collect();
    for pair in reals.chunks(2) {
        match pair {
            [a, b] => out.push([1.0, -(a + b), a * b]),
            [a] => out.push([1.0, -a, 0.0]),
            _ => {}
        }
    }
    out
}

/// The designed filter: sections and overall gain.
pub struct Design {
    sections: Vec<Sos>,
    gain: f64,
}

impl Design {
    /// Synthesize cascaded digital second-order sections and passband-normalized gain from `p` at `rate` Hz.
    pub fn new(p: &[f64], rate: f64) -> Design {
        let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let kind = get(TYPE, 0.0).round().clamp(0.0, 3.0) as usize;
        let mode = get(MODE, 0.0).round().clamp(0.0, 3.0) as usize;
        let band = mode >= 2;
        let nyq = 0.49 * rate;
        let f1 = get(CUTOFF, 59.0).clamp(1.0, nyq);
        let f2 = get(HIGH_CUTOFF, 61.0).clamp(f1 * 1.0001, nyq.max(f1 * 1.0002));
        let ripple = get(PASS_RIPPLE, 0.0);
        // Bilinear frequency prewarping maps digital cutoff f to analog rad/s so critical edges land exactly.
        let warp = |f: f64| 2.0 * rate * (PI * f / rate).tan();
        let (w1, w2) = (warp(f1), warp(f2));
        let w0 = (w1 * w2).sqrt();
        let bw = w2 - w1;
        let order = if get(BY_TRANSITION, 0.0) >= 0.5 {
            // The order estimate uses the analog edges, not the prewarped ones: that is what
            // reproduces the order Audition's greyed field shows ("Notch around 1kHz by 6dB": 12).
            // Band modes have a skirt at each cutoff: Transition Bandwidth sets the one at Cutoff,
            // High width the one at High Cutoff, and the steeper of the two sets the order.
            let t = get(TRANSITION, 7.37).max(0.01);
            let w = get(HIGH_WIDTH, 7.625).max(0.01);
            let (a1, a2) = (2.0 * PI * f1, 2.0 * PI * f2);
            let (a0, abw) = ((a1 * a2).sqrt(), a2 - a1);
            let pass = |f: f64| {
                let ws = 2.0 * PI * f;
                (ws * ws - a0 * a0).abs() / (ws * abw)
            };
            let stop = |f: f64| {
                let ws = 2.0 * PI * f;
                abw * ws / (a0 * a0 - ws * ws).abs().max(1e-9)
            };
            let ratio = match mode {
                0 => (f1 + t).min(nyq) / f1,
                1 => f1 / (f1 - t).max(0.5),
                2 => pass((f1 - t).max(0.5)).min(pass((f2 + w).min(nyq))),
                _ => stop((f1 + t).min(f2)).min(stop((f2 - w).max(f1))),
            };
            order_for(kind, ratio, get(STOP_ATTN, 10.0), ripple)
        } else {
            let n = get(ORDER, 3.0).round().max(1.0) as usize;
            if band { n.div_ceil(2) } else { n }
        };
        let order = order.clamp(1, if kind == 0 { 25 } else { 40 });
        let proto = match kind {
            0 => bessel_poles(order),
            1 => butter_poles(order),
            _ => cheby_poles(order, ripple),
        };
        // Frequency transform: analog poles and zeros (zeros at infinity are left out).
        let mut poles = Vec::new();
        let mut zeros = Vec::new();
        let wc = w1;
        match mode {
            0 => poles.extend(proto.iter().map(|p| p.scale(wc))),
            1 => {
                for p in &proto {
                    poles.push(C::new(wc, 0.0).div(*p));
                    zeros.push(C::new(0.0, 0.0));
                }
            }
            2 => {
                for p in &proto {
                    let b = p.scale(bw);
                    let disc = b.mul(b).sub(C::new(4.0 * w0 * w0, 0.0)).sqrt();
                    poles.push(b.add(disc).scale(0.5));
                    poles.push(b.sub(disc).scale(0.5));
                    zeros.push(C::new(0.0, 0.0));
                }
            }
            _ => {
                for p in &proto {
                    let b = C::new(bw, 0.0).div(*p);
                    let disc = b.mul(b).sub(C::new(4.0 * w0 * w0, 0.0)).sqrt();
                    poles.push(b.add(disc).scale(0.5));
                    poles.push(b.sub(disc).scale(0.5));
                    zeros.push(C::new(0.0, w0));
                    zeros.push(C::new(0.0, -w0));
                }
            }
        }
        // Bilinear transform; zeros at infinity land on z = -1.
        let k = 2.0 * rate;
        let bil = |s: C| C::new(k, 0.0).add(s).div(C::new(k, 0.0).sub(s));
        let zp: Vec<C> = poles.iter().map(|p| bil(*p)).collect();
        let mut zz: Vec<C> = zeros.iter().map(|z| bil(*z)).collect();
        while zz.len() < zp.len() {
            zz.push(C::new(-1.0, 0.0));
        }
        let den = quadratics(&zp);
        let num = quadratics(&zz);
        let sections: Vec<Sos> =
            den.iter().zip(num.iter().chain(std::iter::repeat(&[1.0, 0.0, 0.0]))).map(|(d, n)| Sos { b: *n, a: [d[1], d[2]], z: [0.0; 2] }).collect();
        // Normalise to unity at a pass-band frequency.
        let f_ref = match mode {
            0 | 3 => 0.0,
            1 => 0.5 * rate,
            _ => (w0 / k).atan() * rate / PI,
        };
        let w = 2.0 * PI * f_ref / rate;
        let z1 = C::new(w.cos(), -w.sin());
        let z2 = z1.mul(z1);
        let mut h = C::new(1.0, 0.0);
        for s in &sections {
            let n = C::new(s.b[0], 0.0).add(z1.scale(s.b[1])).add(z2.scale(s.b[2]));
            let d = C::new(1.0, 0.0).add(z1.scale(s.a[0])).add(z2.scale(s.a[1]));
            h = h.mul(n.div(d));
        }
        let norm = if h.abs() > 1e-30 { 1.0 / h.abs() } else { 1.0 };
        Design { sections, gain: norm * 10f64.powf(get(GAIN, 0.0) / 20.0) }
    }

    /// The magnitude response (dB) at `hz`.
    pub fn response_db(&self, hz: f64, rate: f64) -> f64 {
        let w = 2.0 * PI * hz / rate;
        let z1 = C::new(w.cos(), -w.sin());
        let z2 = z1.mul(z1);
        let mut h = C::new(self.gain, 0.0);
        for s in &self.sections {
            let n = C::new(s.b[0], 0.0).add(z1.scale(s.b[1])).add(z2.scale(s.b[2]));
            let d = C::new(1.0, 0.0).add(z1.scale(s.a[0])).add(z2.scale(s.a[1]));
            h = h.mul(n.div(d));
        }
        20.0 * h.abs().max(1e-30).log10()
    }

    /// Return the number of cascaded second-order sections in this filter design.
    pub fn order(&self) -> usize {
        self.sections.len()
    }
}

struct SciRun {
    design: Vec<Vec<Sos>>,
    gain: f64,
}

impl SciRun {
    /// Build a per-channel stateful runner cloned from the synthesized [`Design`].
    fn new(p: &[f64], channels: usize, rate: u32) -> SciRun {
        let d = Design::new(p, f64::from(rate));
        SciRun { design: vec![d.sections.clone(); channels], gain: d.gain }
    }
    /// Stream every channel through its cascaded double-precision second-order sections and output gain.
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        for ((i, o), secs) in input.iter().zip(output.iter_mut()).zip(self.design.iter_mut()) {
            for (x, y) in i.iter().zip(o.iter_mut()) {
                let mut v = f64::from(*x);
                for s in secs.iter_mut() {
                    v = s.tick(v);
                }
                *y = (v * self.gain) as f32;
            }
        }
    }
}

impl Run for SciRun {
    /// Process one offline chunk through the scientific filter cascade.
    fn process(&mut self, _f: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run(input, output);
        Ok(())
    }
}

impl EffectStream for SciRun {
    /// Process one live Effects Rack audio block without allocating.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run(input, output);
    }
    /// Zero all second-order section delay states across every channel.
    fn reset(&mut self) {
        for s in self.design.iter_mut().flatten() {
            s.z = [0.0; 2];
        }
    }
}

impl Effect for ScientificFilter {
    /// Return the stable effect identifier (`"scientific_filter"`).
    fn id(&self) -> &'static str {
        "scientific_filter"
    }
    /// Return the display name (`"Scientific Filter"`).
    fn name(&self) -> &'static str {
        "Scientific Filter"
    }
    /// Return the filter family, mode, cutoff, order/transition, ripple, and gain parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    /// Start an offline scientific filter run for `ctx`'s channel count and sample rate.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(SciRun::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    /// Create a real-time Effects Rack scientific filter stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(SciRun::new(p, channels, rate))))
    }
    /// Reject stateless processing because IIR sections retain delay state across chunks.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Scientific Filter runs through Effect::begin"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(kind: f64, mode: f64, f1: f64, f2: f64, order: f64) -> Vec<f64> {
        vec![kind, mode, f1, f2, 0.0, order, 7.37, 10.0, 1.0, 0.0, 7.625]
    }

    #[test]
    fn butterworth_lowpass_is_3db_down_at_cutoff_and_falls_at_6db_per_order() {
        let d = Design::new(&params(1.0, 0.0, 1000.0, 2000.0, 4.0), 48_000.0);
        assert!((d.response_db(1000.0, 48_000.0) + 3.01).abs() < 0.05);
        assert!(d.response_db(100.0, 48_000.0).abs() < 0.01);
        assert!(d.response_db(8000.0, 48_000.0) < -70.0);
    }

    #[test]
    fn bessel_is_3db_down_at_cutoff() {
        let d = Design::new(&params(0.0, 0.0, 1000.0, 2000.0, 3.0), 48_000.0);
        assert!((d.response_db(1000.0, 48_000.0) + 3.01).abs() < 0.2, "{}", d.response_db(1000.0, 48_000.0));
        let d = Design::new(&params(0.0, 1.0, 1000.0, 2000.0, 5.0), 48_000.0);
        assert!((d.response_db(1000.0, 48_000.0) + 3.01).abs() < 0.3);
    }

    #[test]
    fn band_modes_pass_and_stop_where_they_should() {
        let bp = Design::new(&params(1.0, 2.0, 500.0, 1500.0, 8.0), 48_000.0);
        assert!(bp.response_db(866.0, 48_000.0).abs() < 0.1);
        assert!(bp.response_db(100.0, 48_000.0) < -40.0);
        let bs = Design::new(&params(2.0, 3.0, 950.0, 1050.0, 12.0), 48_000.0);
        assert!(bs.response_db(999.0, 48_000.0) < -20.0);
        assert!(bs.response_db(100.0, 48_000.0).abs() < 1.1);
    }

    #[test]
    fn transition_bandwidth_picks_the_order_audition_shows() {
        // "Notch around 1kHz by 6dB": Chebychev BandStop 950-1050 Hz, 10 Hz transition, 6 dB
        // stop, 0.01 dB ripple: Audition's greyed Order reads 12 (six per skirt).
        let mut p = params(2.0, 3.0, 950.0, 1050.0, 3.0);
        p[BY_TRANSITION] = 1.0;
        p[TRANSITION] = 10.0;
        p[HIGH_WIDTH] = 80.0;
        p[STOP_ATTN] = 6.0;
        p[PASS_RIPPLE] = 0.01;
        let d = Design::new(&p, 48_000.0);
        assert_eq!(2 * d.order(), 12);
        // Tightening High width below Transition Bandwidth makes the upper skirt decide instead.
        p[HIGH_WIDTH] = 2.0;
        let steeper = Design::new(&p, 48_000.0);
        assert!(steeper.order() > d.order());
    }

    #[test]
    fn high_order_designs_stay_stable_and_finite() {
        let x: Vec<f32> = (0..4096).map(|n| (0.25 * (n as f64 * 0.13).sin()) as f32).collect();
        let mut y = vec![0.0f32; x.len()];
        for (kind, order) in [(0.0, 25.0), (1.0, 40.0), (2.0, 40.0), (3.0, 40.0)] {
            for mode in [0.0, 1.0, 2.0, 3.0] {
                let p = params(kind, mode, 400.0, 2000.0, order);
                let mut run = SciRun::new(&p, 1, 48_000);
                run.run(&[&x], &mut [&mut y]);
                assert!(y.iter().all(|v| v.is_finite()), "kind={kind} mode={mode} order={order}");
            }
        }
    }
}
