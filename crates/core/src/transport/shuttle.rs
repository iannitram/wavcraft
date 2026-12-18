use std::ops::Range;

use super::Plan;

/// Shuttle speeds, one per press of L (or J): 1x, 2x, 4x, 8x.
pub const SHUTTLE_SPEEDS: [f64; 4] = [1.0, 2.0, 4.0, 8.0];
/// The slow speed of K+J / K+L (held).
pub const NUDGE_SPEED: f64 = 0.25;
/// Rewind and Fast Forward move the playhead this far at a click.
pub const STEP_SECS: f64 = 1.0;
/// Held longer than this, the Rewind / Fast Forward buttons shuttle instead of stepping.
pub const HOLD_SECS: f64 = 0.35;
/// ... at this level of [`SHUTTLE_SPEEDS`] (4x).
pub const HOLD_LEVEL: i8 = 3;

/// The JKL shuttle: `level` runs from -4 (8x backward) to 4 (8x forward), 0 is stopped; `nudge`
/// is -1 or +1 while K+J or K+L is held (a slow crawl that wins over the level).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shuttle {
    pub level: i8,
    pub nudge: i8,
}

impl Shuttle {
    /// L: play forward; each further press goes up a speed (the top one stays). Coming from
    /// backward it starts forward at 1x.
    pub fn forward(&mut self) {
        self.forward_in(SHUTTLE_SPEEDS.len());
    }

    /// J: the same, backward.
    pub fn backward(&mut self) {
        self.backward_in(SHUTTLE_SPEEDS.len());
    }

    /// [`Shuttle::forward`] over a ladder of `top` speeds.
    pub fn forward_in(&mut self, top: usize) {
        let top = top.clamp(1, 100) as i8;
        self.nudge = 0;
        self.level = if self.level >= 1 { (self.level + 1).min(top) } else { 1 };
    }

    /// [`Shuttle::backward`] over a ladder of `top` speeds.
    pub fn backward_in(&mut self, top: usize) {
        let top = top.clamp(1, 100) as i8;
        self.nudge = 0;
        self.level = if self.level <= -1 { (self.level - 1).max(-top) } else { -1 };
    }

    /// K: stop.
    pub fn stop(&mut self) {
        *self = Shuttle::default();
    }

    /// K+L (`dir` 1) or K+J (`dir` -1) held.
    pub fn nudge_held(&mut self, dir: i8) {
        self.level = 0;
        self.nudge = dir.signum();
    }

    /// The signed speed, 0 when stopped.
    pub fn speed(&self) -> f64 {
        self.speed_in(&SHUTTLE_SPEEDS)
    }

    /// The signed speed with `ladder` as the speeds the levels stand for (ascending, never empty
    /// in practice; empty falls back to the default ladder), 0 when stopped.
    pub fn speed_in(&self, ladder: &[f64]) -> f64 {
        let ladder = if ladder.is_empty() { &SHUTTLE_SPEEDS[..] } else { ladder };
        if self.nudge != 0 {
            return f64::from(self.nudge.signum()) * NUDGE_SPEED;
        }
        let i = usize::from(self.level.unsigned_abs());
        match i {
            0 => 0.0,
            _ => f64::from(self.level.signum()) * ladder[(i - 1).min(ladder.len() - 1)],
        }
    }

    /// Whether anything is shuttling.
    pub fn active(&self) -> bool {
        self.level != 0 || self.nudge != 0
    }
}

/// The speeds the J and L keys step through, from the preference's list (`jkl_speed_steps`): the
/// ones at normal speed or faster, ascending. The first press plays at the slowest of them (1x
/// in the default list), each further press goes up one. An empty result falls back to
/// [`SHUTTLE_SPEEDS`].
pub fn shuttle_ladder(steps: &[f32]) -> Vec<f64> {
    let mut ladder: Vec<f64> = steps.iter().map(|s| f64::from(*s)).filter(|s| s.is_finite() && *s >= 1.0).collect();
    ladder.sort_by(f64::total_cmp);
    ladder.dedup();
    if ladder.is_empty() { SHUTTLE_SPEEDS.to_vec() } else { ladder }
}

/// The readout in the Transport panel: "1x", "-2x", "0.25x".
pub fn speed_label(speed: f64) -> String {
    let mut s = format!("{speed:.2}");
    while s.contains('.') && (s.ends_with('0') || s.ends_with('.')) {
        s.pop();
    }
    format!("{s}x")
}

/// What a shuttle starts playing from a stop: the selection if there is one, else the whole file
/// (so it can run both ways), from the cursor going forward, or from the selection's end / the
/// cursor going backward. `None` when there is nothing to play that way.
pub fn shuttle_plan(selection: &Range<usize>, cursor: usize, frames: usize, looping: bool, backward: bool) -> Option<(Plan, f64)> {
    let total = frames as f64;
    let (sel_a, sel_b) = (selection.start.min(frames) as f64, selection.end.min(frames) as f64);
    let (mut plan, from) = if sel_b > sel_a {
        (Plan::new(sel_a, sel_b), if backward { sel_b - 1.0 } else { sel_a })
    } else {
        let c = (cursor as f64).min(total);
        (Plan::new(0.0, total), if backward { c - 1.0 } else { c })
    };
    plan.looping = looping;
    let ok = if backward { plan.normalize_rev(from).is_some() } else { plan.normalize(from).is_some() };
    ok.then_some((plan, from))
}
