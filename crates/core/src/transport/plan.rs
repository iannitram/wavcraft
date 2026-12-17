use std::ops::Range;

/// Skip Selection plays this long before the skipped part, to hear the cut's lead-in.
pub const SKIP_PREROLL_SECS: f64 = 2.0;
/// ... and this long after it.
pub const SKIP_POSTROLL_SECS: f64 = 2.0;

/// The part of the file being played: `[start, end)` in file frames, whether it repeats, and a
/// part inside it that is jumped over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub start: f64,
    pub end: f64,
    pub looping: bool,
    /// `[skip_start, skip_end)`; empty (`skip_end <= skip_start`) means nothing is skipped.
    pub skip_start: f64,
    pub skip_end: f64,
}

impl Plan {
    pub fn new(start: f64, end: f64) -> Plan {
        Plan { start, end, looping: false, skip_start: 0.0, skip_end: 0.0 }
    }

    fn skip(&self) -> Option<(f64, f64)> {
        (self.skip_end > self.skip_start).then_some((self.skip_start, self.skip_end))
    }

    /// Frames played in one pass: the region less the skipped part inside it.
    pub fn period(&self) -> f64 {
        let region = (self.end - self.start).max(0.0);
        let skipped = self.skip().map_or(0.0, |(a, b)| (b.min(self.end) - a.max(self.start)).max(0.0));
        (region - skipped).max(0.0)
    }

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

/// A hair, so a backward position just inside a boundary is not read as on the other side.
const REV_EPS: f64 = 1e-6;

/// What Play is asked to play.
#[derive(Debug, Clone)]
pub struct Request {
    pub selection: Range<usize>,
    pub cursor: usize,
    pub frames: usize,
    /// The part of the file on screen (for Loop with nothing selected).
    pub view: Range<f64>,
    pub rate: u32,
    pub looping: bool,
    pub skip_selection: bool,
    /// Frames to start before a selection and to carry on after it (0: off).
    pub preroll: usize,
    pub postroll: usize,
}

/// The plan for `req` and the frame to start at, or `None` when there is nothing to play.
///
/// - Skip Selection with a selection: from [`SKIP_PREROLL_SECS`] before it to
///   [`SKIP_POSTROLL_SECS`] after it, jumping over the selection;
/// - a selection: just the selection, or with pre/post-roll from `preroll` before it to
///   `postroll` after it;
/// - Loop with no selection: the view, from the cursor if it is in view;
/// - otherwise: from the cursor to the end of the file.
pub fn plan_for(req: &Request) -> Option<(Plan, f64)> {
    let frames = req.frames as f64;
    let rate = f64::from(req.rate.max(1));
    let (sel_a, sel_b) = (req.selection.start.min(req.frames) as f64, req.selection.end.min(req.frames) as f64);
    let has_sel = sel_b > sel_a;
    let (mut plan, from) = if has_sel && req.skip_selection {
        let start = (sel_a - SKIP_PREROLL_SECS * rate).max(0.0);
        let end = (sel_b + SKIP_POSTROLL_SECS * rate).min(frames);
        let mut p = Plan::new(start, end);
        p.skip_start = sel_a;
        p.skip_end = sel_b;
        (p, start)
    } else if has_sel {
        let start = (sel_a - req.preroll as f64).max(0.0);
        (Plan::new(start, (sel_b + req.postroll as f64).min(frames)), start)
    } else if req.looping {
        let (a, b) = (req.view.start.max(0.0), req.view.end.min(frames));
        let cursor = req.cursor as f64;
        (Plan::new(a, b), if cursor >= a && cursor < b { cursor } else { a })
    } else {
        let c = (req.cursor as f64).min(frames);
        (Plan::new(c, frames), c)
    };
    plan.looping = req.looping;
    (plan.period() > 0.0).then_some((plan, from))
}
