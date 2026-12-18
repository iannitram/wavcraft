//! Synthetic stereo input generator for tests and scripted runs.

use super::InputTap;

/// The rate the fake input runs at.
pub const FAKE_RATE: u32 = 48_000;

/// A synthetic input: a sine at a level, or silence, on two channels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FakeInput {
    pub hz: f32,
    /// Peak level, dBFS (above 0 clamps to full scale, which clips).
    pub level_db: f32,
    phase: f64,
}

impl FakeInput {
    /// `sine:<hz>[:<dBFS>]` (level defaults to -12) or `silence`.
    pub fn parse(spec: &str) -> Result<FakeInput, String> {
        let spec = spec.trim();
        if spec == "silence" {
            return Ok(FakeInput { hz: 0.0, level_db: f32::NEG_INFINITY, phase: 0.0 });
        }
        let mut parts = spec.split(':');
        if parts.next() != Some("sine") {
            return Err(format!("fake input {spec:?}: expected sine:<hz>[:<dBFS>] or silence"));
        }
        let hz: f32 = parts
            .next()
            .and_then(|p| p.parse().ok())
            .filter(|h| *h > 0.0 && *h < FAKE_RATE as f32 / 2.0)
            .ok_or("fake input: the frequency must be above 0 and below half the rate")?;
        let level_db: f32 = match parts.next() {
            Some(p) => p.parse().map_err(|_| format!("fake input: bad level {p:?}"))?,
            None => -12.0,
        };
        Ok(FakeInput { hz, level_db, phase: 0.0 })
    }

    /// The next `frames` frames, interleaved stereo, fed to `tap` as an input callback would
    /// (no allocation).
    pub fn feed(&mut self, tap: &InputTap, frames: usize) {
        let amp = if self.level_db.is_finite() { 10f32.powf(self.level_db / 20.0) } else { 0.0 };
        let step = std::f64::consts::TAU * f64::from(self.hz) / f64::from(FAKE_RATE);
        let start = self.phase;
        tap.feed((0..frames * 2).map(|i| (amp * (start + step * (i / 2) as f64).sin() as f32).clamp(-1.0, 1.0)), 2);
        self.phase = (start + step * frames as f64) % std::f64::consts::TAU;
    }
}
