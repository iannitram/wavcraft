use super::Plan;

/// A hair, so a backward position just inside a boundary is not read as on the other side.
const REV_EPS: f64 = 1e-6;

impl Plan {
    /// Like [`Plan::normalize`] for playing backwards: valid positions are `[start, end)`; one
    /// at or past the end is brought just inside it, one inside the skipped part moves to just
    /// before it, and one before the start wraps to the end in a loop or is `None` (finished).
    pub fn normalize_rev(&self, pos: f64) -> Option<f64> {
        if !pos.is_finite() || self.period() <= 0.0 {
            return None;
        }
        let mut pos = pos.min(self.end - REV_EPS);
        for _ in 0..4 {
            if let Some((a, b)) = self.skip()
                && pos >= a
                && pos < b
            {
                pos = a - REV_EPS;
            }
            if pos < self.start {
                if !self.looping {
                    return None;
                }
                let span = self.end - self.start;
                pos = self.end - (self.start - pos) % span;
                if pos >= self.end {
                    pos = self.end - REV_EPS;
                }
                continue;
            }
            return Some(pos);
        }
        None
    }

    /// Move `delta` frames from `pos`: forward for a positive `delta` (as [`Plan::advance`]),
    /// backward for a negative one, jumping the skipped part and wrapping in a loop. `None` when
    /// playback finishes on the way.
    pub fn advance_signed(&self, pos: f64, delta: f64, wraps: &mut u32) -> Option<f64> {
        if delta >= 0.0 {
            return self.advance(pos, delta, wraps);
        }
        let mut pos = self.normalize_rev(pos)?;
        let mut left = -delta;
        if self.looping {
            let period = self.period();
            let passes = (left / period).floor();
            if passes >= 1.0 {
                *wraps = wraps.saturating_add(passes.min(f64::from(u32::MAX)) as u32);
                left -= passes * period;
            }
        }
        for _ in 0..8 {
            let skip_below = self.skip().filter(|(_, b)| pos >= *b);
            let boundary = skip_below.map_or(self.start, |(_, b)| b);
            if pos - left >= boundary {
                return self.normalize_rev(pos - left);
            }
            left -= pos - boundary;
            match skip_below {
                // Over the skipped part: on from just before it.
                Some((a, _)) if a > self.start => pos = a,
                // Past the start: finished, or round to the end in a loop.
                _ => {
                    if !self.looping {
                        return None;
                    }
                    pos = self.end;
                    *wraps = wraps.saturating_add(1);
                }
            }
        }
        self.normalize_rev(pos)
    }
}
