use super::Plan;

impl Plan {
    /// Where playback really is when it has reached `pos`: a position inside the skipped part
    /// moves to its end; a position past the end wraps to the start in a loop (keeping the
    /// overshoot) or is `None` (finished). Positions before the start are played from there.
    pub fn normalize(&self, pos: f64) -> Option<f64> {
        if !pos.is_finite() || self.period() <= 0.0 {
            return None;
        }
        let mut pos = pos.max(self.start);
        // A pass can cross the skip and the end: a few steps always settle it.
        for _ in 0..4 {
            if let Some((a, b)) = self.skip()
                && pos >= a
                && pos < b
            {
                pos = b;
            }
            if pos >= self.end {
                if !self.looping {
                    return None;
                }
                let span = self.end - self.start;
                pos = self.start + (pos - self.end) % span;
                continue;
            }
            return Some(pos);
        }
        None
    }

    /// Move `delta` frames forward from `pos` (a position `normalize` gave), jumping the skipped
    /// part and wrapping in a loop. `None` when playback finishes on the way. `wraps` counts the
    /// times it went round.
    pub fn advance(&self, pos: f64, delta: f64, wraps: &mut u32) -> Option<f64> {
        let mut pos = self.normalize(pos)?;
        let mut left = delta.max(0.0);
        if self.looping {
            // Whole passes bring it back to the same place.
            let period = self.period();
            let passes = (left / period).floor();
            if passes >= 1.0 {
                *wraps = wraps.saturating_add(passes.min(f64::from(u32::MAX)) as u32);
                left -= passes * period;
            }
        }
        for _ in 0..8 {
            let boundary = match self.skip() {
                Some((a, _)) if pos < a => a.min(self.end),
                _ => self.end,
            };
            if pos + left < boundary {
                return Some(pos + left);
            }
            left -= boundary - pos;
            let wrapped = boundary >= self.end;
            pos = self.normalize(boundary)?;
            if wrapped {
                *wraps = wraps.saturating_add(1);
            }
        }
        Some(pos)
    }
}
