//! Stateful SplitMix64 generator and error-feedback [`Ditherer`] implementation.

use crate::save::quantize;

use super::{DitherSettings, DitherType};

/// SplitMix64: a small, fast generator with good statistics for noise.
#[derive(Debug, Clone)]
struct Rng(u64);

impl Rng {
    /// Advances the generator state and returns the next 64-bit word.
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [-0.5, 0.5).
    fn uniform(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64 - 0.5
    }
}

/// Quantises one channel to an integer depth with the chosen dither and shaping. Make one per
/// channel and keep it for the whole channel.
#[derive(Debug, Clone)]
pub struct Ditherer {
    dither: DitherType,
    taps: &'static [f64],
    rng: Rng,
    /// The last rounding errors, newest first, in LSB.
    history: [f64; 2],
}

impl Ditherer {
    /// For channel `channel` of a file (each channel has its own random stream).
    pub fn new(settings: &DitherSettings, channel: usize) -> Ditherer {
        let stream = settings.seed ^ (channel as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93);
        let mut rng = Rng(stream);
        rng.next_u64(); // decorrelate neighbouring seeds
        Ditherer { dither: settings.dither, taps: settings.shaping.taps(), rng, history: [0.0; 2] }
    }

    /// `x` (full scale ±1) as a `bits`-bit integer. NaN is 0; out-of-range values clamp.
    pub fn quantize(&mut self, x: f32, bits: u32) -> i32 {
        if self.dither == DitherType::None && self.taps.is_empty() {
            return quantize(x, bits);
        }
        let scale = (1u64 << (bits - 1)) as f64;
        if x.is_nan() {
            self.history = [0.0; 2];
            return 0;
        }
        let mut u = f64::from(x).clamp(-2.0, 2.0) * scale; // infinities must not reach the feedback
        for (c, e) in self.taps.iter().zip(&self.history) {
            u -= c * e;
        }
        let noise = match self.dither {
            DitherType::None => 0.0,
            DitherType::Rectangular => self.rng.uniform(),
            DitherType::Triangular => self.rng.uniform() + self.rng.uniform(),
        };
        let q = (u + noise).round();
        // The error of the unclamped value, so clipping can't wind the feedback up.
        self.history = [q - u, self.history[0]];
        q.clamp(-scale, scale - 1.0) as i32
    }

    /// Quantise `input` into `out` (same length; extra `out` is left alone).
    pub fn process(&mut self, input: &[f32], bits: u32, out: &mut [i32]) {
        for (o, &x) in out.iter_mut().zip(input) {
            *o = self.quantize(x, bits);
        }
    }
}
