use super::TimeFormat;
use crate::tempo::Tempo;

impl TimeFormat {
    /// The smallest "round" ruler step, in seconds, that is at least `min_seconds`, in this
    /// format's own units: samples in 1-2-5 steps, SMPTE frames below a second, else seconds
    /// (A107).
    pub fn tick_step(self, min_seconds: f64, sample_rate: u32) -> f64 {
        self.tick_step_with(min_seconds, sample_rate, &Tempo::default())
    }

    /// [`tick_step`](Self::tick_step) with the document's tempo for Bars and Beats: sixty-fourths
    /// of a beat up to a beat, then 1, 2, 4 ... bars.
    pub fn tick_step_with(self, min_seconds: f64, sample_rate: u32, tempo: &Tempo) -> f64 {
        let rate = f64::from(sample_rate.max(1));
        match self {
            TimeFormat::BarsBeats => {
                let (beat, bar) = (tempo.beat_seconds(), tempo.bar_seconds());
                let mut candidates: Vec<f64> = [64.0, 32.0, 16.0, 8.0, 4.0, 2.0, 1.0].iter().map(|d| beat / d).collect();
                candidates.extend((0..20).map(|k| bar * f64::from(1u32 << k)));
                candidates.into_iter().find(|s| *s >= min_seconds).unwrap_or(bar * 1_048_576.0)
            }
            TimeFormat::Samples => {
                let min_frames = (min_seconds * rate).max(1.0);
                let mut decade = 1.0f64;
                loop {
                    if let Some(m) = [1.0, 2.0, 5.0].iter().map(|m| m * decade).find(|f| *f >= min_frames) {
                        return m / rate;
                    }
                    decade *= 10.0;
                }
            }
            TimeFormat::Decimal | TimeFormat::Compact => seconds_step(min_seconds),
            _ => {
                // SMPTE: whole frames below a second.
                const FRAMES: [f64; 5] = [1.0, 2.0, 5.0, 10.0, 15.0];
                let frame = self.smpte().map_or(1.0 / 30.0, |r| r.frame_seconds());
                FRAMES.iter().map(|f| f * frame).find(|s| *s >= min_seconds).unwrap_or_else(|| seconds_step(min_seconds.max(1.0)))
            }
        }
    }

    /// How many equal parts the fine (minor) ticks cut a labelled step of `step_seconds` into:
    /// 1 when it cannot be cut into whole units of the format (one sample, one SMPTE frame).
    pub fn subdivisions(self, step_seconds: f64, sample_rate: u32) -> u32 {
        self.subdivisions_with(step_seconds, sample_rate, &Tempo::default())
    }

    /// [`subdivisions`](Self::subdivisions) with the document's tempo for Bars and Beats: a bar
    /// cuts into its beats, a beat into quarters, a double bar in halves.
    pub fn subdivisions_with(self, step_seconds: f64, sample_rate: u32, tempo: &Tempo) -> u32 {
        if self == TimeFormat::BarsBeats {
            let near = |a: f64, b: f64| (a - b).abs() <= b.abs() * 1e-6 + 1e-12;
            let (beat, bar) = (tempo.beat_seconds(), tempo.bar_seconds());
            return if near(step_seconds, bar) {
                tempo.numerator.max(1)
            } else if step_seconds > bar {
                2
            } else if near(step_seconds, beat) {
                4
            } else if near(step_seconds, 2.0 * beat) {
                2
            } else {
                1
            };
        }
        let rate = f64::from(sample_rate.max(1));
        let near = |a: f64, b: f64| (a - b).abs() <= b.abs() * 1e-6 + 1e-12;
        // The 1-2-5 ladder below a decade: 1 -> 5 parts, 2 -> 2, 5 -> 5.
        let ladder = |units: f64| -> u32 {
            let decade = 10f64.powf(units.log10().floor());
            let m = units / decade;
            if near(m, 2.0) { 2 } else { 5 }
        };
        let whole_seconds = |s: f64| -> u32 {
            match s {
                s if s < 10.0 => ladder(s),
                s if near(s, 10.0) => 5,
                s if near(s, 30.0) => 3,
                s if near(s, 60.0) => 6,
                s if near(s, 120.0) => 4,
                s if near(s, 300.0) => 5,
                s if near(s, 600.0) => 5,
                s if near(s, 1800.0) => 6,
                _ => 6,
            }
        };
        match self {
            TimeFormat::Samples => {
                let frames = (step_seconds * rate).round();
                if frames < 2.0 { 1 } else { ladder(frames) }
            }
            _ if step_seconds < 1.0 - 1e-9 && self.smpte().is_some() => {
                let frame = self.smpte().map_or(1.0 / 30.0, |r| r.frame_seconds());
                match (step_seconds / frame).round() as u32 {
                    2 => 2,
                    5 => 5,
                    10 => 5,
                    15 => 3,
                    _ => 1,
                }
            }
            _ => whole_seconds(step_seconds),
        }
    }
}

/// The smallest "round" number of seconds that is at least `min_seconds`.
fn seconds_step(min_seconds: f64) -> f64 {
    const STEPS: [f64; 19] = [0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0];
    STEPS.iter().copied().find(|s| *s >= min_seconds).unwrap_or(3600.0)
}
