//! Decibel conversions, parameter access, one-pole smoothers, peak envelope followers, and
//! static compression gain-reduction curves.

/// Level floor for silence, dB.
pub(in crate::effects::compressors) const FLOOR_DB: f64 = -200.0;

/// Convert linear amplitude `x` to decibels, clamping signals at or below `1e-10` to [`FLOOR_DB`].
pub(in crate::effects::compressors) fn to_db(x: f64) -> f64 {
    if x > 1e-10 { 20.0 * x.log10() } else { FLOOR_DB }
}

/// Convert a decibel level `db` to a linear amplitude multiplier (`10^(db / 20)`).
pub(in crate::effects::compressors) fn from_db(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// The share a one-pole follower moves each frame for a time constant of `ms`.
pub(in crate::effects::compressors) fn coef(ms: f64, rate: f64) -> f64 {
    if ms <= 0.0 { 1.0 } else { 1.0 - (-1.0 / (ms * 0.001 * rate)).exp() }
}

/// Read finite parameter `i` from `p`, falling back to `d` when absent or non-finite.
pub(in crate::effects::compressors) fn get(p: &[f64], i: usize, d: f64) -> f64 {
    p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d)
}

/// A gain smoother: moves `g` (dB) towards a target at the attack share when the target is lower
/// and the release share when it is higher.
#[derive(Clone, Copy)]
pub(in crate::effects::compressors) struct Smooth {
    pub(in crate::effects::compressors) g: f64,
    att: f64,
    rel: f64,
}

impl Smooth {
    /// Create a gain-reduction smoother initialized at 0 dB with attack/release time constants in ms.
    pub(in crate::effects::compressors) fn new(att_ms: f64, rel_ms: f64, rate: f64) -> Smooth {
        Smooth { g: 0.0, att: coef(att_ms, rate), rel: coef(rel_ms, rate) }
    }
    /// Advance one frame toward `target` (dB), using attack when gain falls and release when it recovers.
    pub(in crate::effects::compressors) fn step(&mut self, target: f64) -> f64 {
        let k = if target < self.g { self.att } else { self.rel };
        self.g += k * (target - self.g);
        self.g
    }
}

/// A peak envelope (linear) with attack and release.
#[derive(Clone, Copy)]
pub(in crate::effects::compressors) struct Envelope {
    pub(in crate::effects::compressors) e: f64,
    att: f64,
    rel: f64,
}

impl Envelope {
    /// Create a linear peak envelope follower initialized at 0 with attack/release time constants in ms.
    pub(in crate::effects::compressors) fn new(att_ms: f64, rel_ms: f64, rate: f64) -> Envelope {
        Envelope { e: 0.0, att: coef(att_ms, rate), rel: coef(rel_ms, rate) }
    }
    /// Advance the envelope one frame toward linear input level `x`.
    pub(in crate::effects::compressors) fn step(&mut self, x: f64) -> f64 {
        let k = if x > self.e { self.att } else { self.rel };
        self.e += k * (x - self.e);
        self.e
    }
}

/// The gain reduction (dB, at most 0) of a compressor at `level` dB: hard knee, or a quadratic
/// soft knee `knee` dB wide.
pub(in crate::effects::compressors) fn compress_db(level: f64, threshold: f64, ratio: f64, knee: f64) -> f64 {
    let over = level - threshold;
    let slope = 1.0 / ratio.max(1.0) - 1.0;
    if knee > 0.0 && over.abs() <= knee / 2.0 {
        let t = over + knee / 2.0;
        // Quadratic soft-knee transition joins 0 dB below threshold - knee/2 to linear slope above threshold + knee/2.
        slope * t * t / (2.0 * knee)
    } else if over > 0.0 {
        slope * over
    } else {
        0.0
    }
}
