/// The voice modes' onset softening: a sound that starts out of silence, or jumps up, fades in
/// from the old level instead. Audition does this in spectral blocks. This is a simpler gain on
/// the whole signal, fitted to its output on tones, noise and voice-like sounds: within 4 to 9 %
/// of it on most tone starts, against about 25 % without.
pub(super) struct Softener {
    /// Followers of the level and of the step between samples.
    level: f64,
    step: f64,
    last: Vec<f64>,
    /// The level before the last rise.
    before: f64,
    /// How far through a fade it is, 0 to 1; 1 when there is none.
    along: f64,
    fall: f64,
    /// Frames in a millisecond, and samples per sample at 48 kHz.
    per_ms: f64,
    scale: f64,
}

/// The smallest rise that counts: this many times the level, and this step between samples.
const JUMP: f64 = 1.8;
const LEAST_STEP: f64 = 0.0008;
/// A 1 kHz tone's fade, ms. Lower sounds take longer, by this power of the frequency.
const FADE_MS: f64 = 25.0;
const FADE_POWER: f64 = 0.35;
/// A 1 kHz tone's largest step between samples over its peak, at 48 kHz.
const STEP_1K: f64 = 0.1309;
const FALL_MS: f64 = 20.0;

impl Softener {
    pub(super) fn new(channels: usize, rate: f64) -> Softener {
        let per_ms = rate / 1000.0;
        Softener {
            level: 0.0,
            step: 0.0,
            last: vec![0.0; channels],
            before: 0.0,
            along: 1.0,
            fall: (-1.0 / (FALL_MS * per_ms)).exp(),
            per_ms,
            scale: rate / 48_000.0,
        }
    }

    /// The gain for the next frame, whose samples are `frame`.
    pub(super) fn gain(&mut self, frame: impl Iterator<Item = f64>) -> f64 {
        let (mut peak, mut step) = (0.0f64, 0.0f64);
        for (x, last) in frame.zip(&mut self.last) {
            peak = peak.max(x.abs());
            step = step.max((x - *last).abs() * self.scale);
            *last = x;
        }
        self.level = peak.max(self.level * self.fall);
        self.step = step.max(self.step * self.fall);
        let pitch = self.step / self.level.max(1e-12);
        if self.along >= 1.0 {
            let rise = self.level - self.before;
            if self.level <= self.before * JUMP || rise * pitch.min(2.0) <= LEAST_STEP {
                self.before = self.level;
                return 1.0;
            }
            self.along = 0.0;
        }
        self.along += (pitch / STEP_1K).clamp(0.1, 8.0).powf(FADE_POWER) / (FADE_MS * self.per_ms);
        let (old, new) = (self.before.powi(2), self.level.powi(2));
        let share = (old + (new - old).max(0.0) * self.along.min(1.0).powi(4)) / new.max(1e-20);
        if share >= 1.0 {
            self.along = 1.0;
            self.before = self.level;
            return 1.0;
        }
        share.sqrt()
    }

    pub(super) fn clear(&mut self) {
        (self.level, self.step, self.before, self.along) = (0.0, 0.0, 0.0, 1.0);
        self.last.iter_mut().for_each(|v| *v = 0.0);
    }
}
