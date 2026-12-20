use std::time::Duration;

/// Edit crossfade lengths (Audition's Preferences > Data). 0 turns one off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crossfades {
    /// Where Delete or Cut closes a gap ("Smooth delete/cut boundaries with crossfades of 2 ms").
    pub cut_join: Duration,
    /// Every other boundary an edit makes ("Smooth all edit boundaries by crossfading 5 ms").
    pub edge: Duration,
}

impl Crossfades {
    /// No crossfades: every splice is exact.
    pub const NONE: Crossfades = Crossfades { cut_join: Duration::ZERO, edge: Duration::ZERO };

    /// A duration in frames at `sample_rate`, to the nearest frame.
    pub fn frames(d: Duration, sample_rate: u32) -> u64 {
        (d.as_secs_f64() * f64::from(sample_rate)).round() as u64
    }
}

impl Default for Crossfades {
    fn default() -> Self {
        Crossfades { cut_join: Duration::from_millis(2), edge: Duration::from_millis(5) }
    }
}

/// The two gains of a crossfade `n` frames long at frame `i`: `(outgoing, incoming)`. A raised
/// cosine whose gains sum to 1, so audio that is the same on both sides passes unchanged.
pub fn crossfade_gain(i: u64, n: u64) -> (f64, f64) {
    let t = (i as f64 + 0.5) / n as f64;
    let incoming = 0.5 - 0.5 * (std::f64::consts::PI * t).cos();
    (1.0 - incoming, incoming)
}
