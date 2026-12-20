use std::f64::consts::TAU;

use crate::effects::ParamDesc;

use super::registry::{Generator, Source, db_to_gain};

/// Waveform names, in the order of the `wave` choice.
pub const WAVES: &[&str] = &["Sine", "Triangle", "Square", "Sawtooth"];

/// Generate › Tones: one waveform at a base frequency, with up to four more components at whole
/// multiples of it (harmonics 2 to 5), each a share of the base's level.
pub struct Tones;

impl Generator for Tones {
    fn id(&self) -> &'static str {
        "tone"
    }
    fn name(&self) -> &'static str {
        "Generate Tones"
    }
    fn parameters(&self) -> &'static [ParamDesc] {
        const P: &[ParamDesc] = &[
            ParamDesc::number("freq", "Base frequency", 20.0, 20000.0, 440.0, "Hz"),
            ParamDesc::choice("wave", "Waveform", WAVES, 0),
            ParamDesc::db("amp", "Amplitude", -96.0, 0.0, -6.0),
            ParamDesc::time("dur", "Duration", 0.01, 3600.0, 1.0, "s"),
            ParamDesc::percent("h2", "2nd harmonic", 0.0, 100.0, 0.0),
            ParamDesc::percent("h3", "3rd harmonic", 0.0, 100.0, 0.0),
            ParamDesc::percent("h4", "4th harmonic", 0.0, 100.0, 0.0),
            ParamDesc::percent("h5", "5th harmonic", 0.0, 100.0, 0.0),
        ];
        P
    }
    fn source(&self, params: &[f64], sample_rate: u32, _channel: usize, _seed: u64) -> Box<dyn Source> {
        let rate = f64::from(sample_rate.max(1));
        let wave = params[1] as u8;
        let mut parts = vec![(params[0], 1.0)];
        for (k, share) in params[4..8].iter().enumerate() {
            let f = params[0] * (k + 2) as f64;
            // A component at or past the Nyquist frequency would fold back; leave it out.
            if *share > 0.0 && f < rate / 2.0 {
                parts.push((f, share / 100.0));
            }
        }
        let total: f64 = parts.iter().map(|(_, a)| a).sum();
        let gain = db_to_gain(params[2]) / total;
        Box::new(ToneSource { parts: parts.into_iter().map(|(f, a)| Part { step: f / rate, phase: 0.0, amp: a * gain }).collect(), wave })
    }
}

struct Part {
    /// Cycles a sample.
    step: f64,
    /// 0 to 1.
    phase: f64,
    amp: f64,
}

struct ToneSource {
    parts: Vec<Part>,
    wave: u8,
}

/// One cycle of `wave` at `phase` (0 to 1), from -1 to 1.
fn shape(wave: u8, phase: f64) -> f64 {
    match wave {
        0 => (phase * TAU).sin(),
        1 => 1.0 - 4.0 * (phase - 0.5).abs(),
        2 => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        _ => 2.0 * phase - 1.0,
    }
}

impl Source for ToneSource {
    fn fill(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        let wave = self.wave;
        for p in &mut self.parts {
            for o in out.iter_mut() {
                *o += (shape(wave, p.phase) * p.amp) as f32;
                p.phase += p.step;
                p.phase -= p.phase.floor();
            }
        }
    }
}
