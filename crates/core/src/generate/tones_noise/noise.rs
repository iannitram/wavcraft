use crate::effects::ParamDesc;

use super::registry::{Generator, Source, db_to_gain};

/// Noise colours, in the order of the `color` choice.
pub const COLORS: &[&str] = &["White", "Pink", "Brown"];

/// Generate › Noise: white, pink (about -3 dB an octave) or brown (about -6 dB an octave).
pub struct Noise;

impl Generator for Noise {
    fn id(&self) -> &'static str {
        "noise"
    }
    fn name(&self) -> &'static str {
        "Generate Noise"
    }
    fn parameters(&self) -> &'static [ParamDesc] {
        const P: &[ParamDesc] = &[
            ParamDesc::choice("color", "Color", COLORS, 0),
            ParamDesc::db("amp", "Amplitude", -96.0, 0.0, -12.0),
            ParamDesc::time("dur", "Duration", 0.01, 3600.0, 1.0, "s"),
        ];
        P
    }
    fn source(&self, params: &[f64], _sample_rate: u32, channel: usize, seed: u64) -> Box<dyn Source> {
        Box::new(NoiseSource {
            rng: XorShift::new(seed ^ (channel as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)),
            color: params[0] as u8,
            ceiling: db_to_gain(params[1]),
            pink: [0.0; 3],
            brown: 0.0,
        })
    }
}

/// A tiny xorshift64* generator: noise needs speed and repeatability, not secrecy.
pub struct XorShift(u64);

impl XorShift {
    pub fn new(seed: u64) -> XorShift {
        // The state may not be 0.
        XorShift(if seed == 0 { 0x2545_F491_4F6C_DD1D } else { seed })
    }
    /// The next value, uniform from -1 to 1.
    pub fn next_signed(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let v = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (v >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }
}

struct NoiseSource {
    rng: XorShift,
    color: u8,
    ceiling: f64,
    /// Paul Kellet's three-pole pink filter.
    pink: [f64; 3],
    brown: f64,
}

/// Gains that put the colours at a similar loudness, found by measuring (see the tests).
const PINK_GAIN: f64 = 0.25;
const BROWN_GAIN: f64 = 3.5;

impl Source for NoiseSource {
    fn fill(&mut self, out: &mut [f32]) {
        for o in out.iter_mut() {
            let w = self.rng.next_signed();
            let v = match self.color {
                0 => w,
                1 => {
                    self.pink[0] = 0.99765 * self.pink[0] + w * 0.0990460;
                    self.pink[1] = 0.96300 * self.pink[1] + w * 0.2965164;
                    self.pink[2] = 0.57000 * self.pink[2] + w * 1.0526913;
                    (self.pink[0] + self.pink[1] + self.pink[2] + w * 0.1848) * PINK_GAIN
                }
                _ => {
                    // A leaky integrator: brown noise without drifting away.
                    self.brown = (self.brown + 0.02 * w) / 1.02;
                    self.brown * BROWN_GAIN
                }
            };
            *o = (v.clamp(-1.0, 1.0) * self.ceiling) as f32;
        }
    }
}
