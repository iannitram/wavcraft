use super::Plan;

impl Plan {
    /// Where playback is `delta` (>= 0) frames of play after `from`, going backward when `rev`:
    /// the one rule the player's read-ahead thread and the window both use to map the play
    /// order onto file frames. `None` when playback has finished by then.
    pub fn position_after(&self, from: f64, delta: f64, rev: bool, wraps: &mut u32) -> Option<f64> {
        match (rev, delta > 0.0) {
            (false, _) => self.advance(from, delta, wraps),
            (true, false) => self.normalize_rev(from),
            (true, true) => self.advance_signed(from, -delta, wraps),
        }
    }

    /// How many frames play from `from` (as `normalize` / `normalize_rev` gave it) until
    /// playback finishes, going backward when `rev`; infinite in a loop, 0 when nothing plays.
    pub fn frames_from(&self, from: f64, rev: bool) -> f64 {
        if self.looping {
            return if self.period() > 0.0 { f64::INFINITY } else { 0.0 };
        }
        let Some(p) = (if rev { self.normalize_rev(from) } else { self.normalize(from) }) else { return 0.0 };
        let skipped = |lo: f64, hi: f64| self.skip().map_or(0.0, |(a, b)| (b.min(hi) - a.max(lo)).max(0.0));
        if rev {
            let top = p.floor() + 1.0;
            ((top - self.start) - skipped(self.start, top)).max(0.0)
        } else {
            ((self.end - p) - skipped(p, self.end)).max(0.0)
        }
    }

    /// How many consecutive file frames, starting at the one `pos` falls in and going backward
    /// when `rev`, are played one after the other with no jump (at least 1): the run the
    /// read-ahead thread can copy from the store in one read.
    pub fn run_len(&self, pos: f64, rev: bool) -> u64 {
        if rev {
            let boundary = match self.skip() {
                Some((_, b)) if pos >= b => b,
                _ => self.start,
            };
            ((pos.floor() - boundary.ceil()) + 1.0).max(1.0) as u64
        } else {
            let boundary = match self.skip() {
                Some((a, _)) if pos < a => a.min(self.end),
                _ => self.end,
            };
            (boundary - pos.floor()).ceil().max(1.0) as u64
        }
    }
}
