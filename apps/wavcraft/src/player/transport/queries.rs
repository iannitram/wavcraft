//! Playback state, position, loop count, underrun and metering queries.

use std::sync::atomic::Ordering;

use wavcraft_core::transport::Plan;

use super::super::Player;

impl Player {
    /// The plan being played, or `None` when nothing is playing (a pause or a stop has none).
    pub fn playing_plan(&self) -> Option<Plan> {
        let now = self.shared.snapshot();
        now.playing.then_some(now.plan)
    }

    /// Whether a play is running (a paused one is not).
    pub fn is_playing(&self) -> bool {
        self.shared.snapshot().playing
    }

    /// Times the loop has gone round since playback started.
    pub fn wraps(&self) -> u32 {
        self.wraps_base.load(Ordering::Relaxed).saturating_add(self.shared.snapshot().wraps())
    }

    /// How many audio callbacks found the read-ahead ring dry since start-up (each played silence
    /// for that buffer).
    pub fn underruns(&self) -> u64 {
        self.shared.underruns.load(Ordering::Relaxed)
    }

    /// The largest sample magnitude sent on the first two channels since the last call, and start over.
    pub fn take_levels(&self) -> [f32; 2] {
        self.shared.levels.take()
    }

    /// The energy since the last call, as `(sum of squares, frames)` per channel, and start over.
    pub fn take_energy(&self) -> [(f32, u64); 2] {
        self.shared.levels.take_energy()
    }

    /// Record a block's peaks as if the callback had sent them (the control channel's `METERS PUSH`).
    pub fn push_levels(&self, peaks: [f32; 2]) {
        self.shared.levels.record(0, peaks[0]);
        self.shared.levels.record(1, peaks[1]);
        self.shared.levels.record_energy(0, peaks[0] * peaks[0], 1);
        self.shared.levels.record_energy(1, peaks[1] * peaks[1], 1);
    }

    /// The frame being played right now (where a paused play will carry on).
    pub fn position(&self) -> usize {
        self.position_f64() as usize
    }

    fn position_f64(&self) -> f64 {
        if let Some(h) = *self.held.lock().unwrap_or_else(|e| e.into_inner()) {
            return h.pos.max(0.0);
        }
        self.shared.snapshot().file_position().max(0.0)
    }
}
