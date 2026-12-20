//! Decibel conversion, mic-check summary statistics, and level verdicts.

/// A peak under this, dBFS, is too quiet to record from.
pub const QUIET_BELOW_DB: f32 = -30.0;

/// `20 log10(x)`, with silence as negative infinity.
pub fn to_db(linear: f32) -> f32 {
    if linear > 0.0 { 20.0 * linear.log10() } else { f32::NEG_INFINITY }
}

/// What a listening run heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputStats {
    /// Largest magnitude, linear.
    pub peak: f32,
    /// Root-mean-square over every sample of every channel, linear.
    pub rms: f32,
    pub samples: u64,
    pub clips: u64,
}

/// The mic check's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing came in, or the peak stayed under [`QUIET_BELOW_DB`].
    TooQuiet,
    Ok,
    /// At least one sample reached full scale.
    Clipping,
}

impl Verdict {
    pub fn word(self) -> &'static str {
        match self {
            Verdict::TooQuiet => "too-quiet",
            Verdict::Ok => "ok",
            Verdict::Clipping => "clipping",
        }
    }

    pub fn advice(self) -> &'static str {
        match self {
            Verdict::TooQuiet => "Too quiet: raise the input gain or move closer.",
            Verdict::Ok => "Level is fine.",
            Verdict::Clipping => "Clipping: lower the input gain.",
        }
    }
}

impl InputStats {
    pub fn peak_db(&self) -> f32 {
        to_db(self.peak)
    }

    pub fn average_db(&self) -> f32 {
        to_db(self.rms)
    }

    pub fn verdict(&self) -> Verdict {
        if self.clips > 0 {
            Verdict::Clipping
        } else if self.samples == 0 || self.peak_db() < QUIET_BELOW_DB {
            Verdict::TooQuiet
        } else {
            Verdict::Ok
        }
    }

    /// `peak=<dBFS> average=<dBFS> clips=<n> verdict=<word>` (`-inf` for silence).
    pub fn line(&self) -> String {
        let f = |v: f32| if v.is_finite() { format!("{v:.2}") } else { "-inf".to_string() };
        format!("peak={} average={} clips={} verdict={}", f(self.peak_db()), f(self.average_db()), self.clips, self.verdict().word())
    }
}
