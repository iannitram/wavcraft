use super::Plan;

/// Scrubbing grains: each drag step plays this much of the file (times the speed).
pub const GRAIN_SECS: f64 = 0.08;
/// The speed of a scrub grain never goes beyond this, either way.
pub const SCRUB_MAX_SPEED: f64 = 4.0;
/// ... or below this (a slow drag still sounds).
pub const SCRUB_MIN_SPEED: f64 = 0.25;
/// The fade at each end of a grain, so it does not click.
pub const GRAIN_FADE_SECS: f64 = 0.006;

/// Follows a drag of the playhead: the speed of each step comes from how far and how fast it moved.
#[derive(Debug, Clone, Copy, Default)]
pub struct Scrub {
    last: Option<(f64, f64)>,
}

impl Scrub {
    /// The playhead is at `frame` at time `now` (seconds). Returns the signed speed of the grain
    /// to play there: the drag's speed in file-seconds per second, clamped; 1x for the first.
    pub fn touch(&mut self, frame: f64, now: f64, rate: u32) -> f64 {
        let speed = match self.last {
            Some((f0, t0)) if now > t0 && frame != f0 => {
                let v = (frame - f0) / ((now - t0) * f64::from(rate.max(1)));
                v.signum() * v.abs().clamp(SCRUB_MIN_SPEED, SCRUB_MAX_SPEED)
            }
            // Not moving: keep the direction it last had, forward at the start.
            Some((f0, _)) if frame == f0 => SCRUB_MIN_SPEED,
            _ => 1.0,
        };
        self.last = Some((frame, now));
        speed
    }

    pub fn end(&mut self) {
        self.last = None;
    }
}

/// The grain to play for the playhead at `frame` going at `speed`: a plan and the frame to
/// start at (backward grains run from `frame` down).
pub fn grain_plan(frame: f64, speed: f64, rate: u32, frames: usize) -> Option<(Plan, f64)> {
    let total = frames as f64;
    let len = (GRAIN_SECS * f64::from(rate.max(1)) * speed.abs()).max(2.0);
    let frame = frame.clamp(0.0, total);
    if speed >= 0.0 {
        let plan = Plan::new(frame, (frame + len).min(total));
        plan.normalize(frame).map(|from| (plan, from))
    } else {
        let plan = Plan::new((frame - len).max(0.0), frame);
        let from = frame - 1.0;
        plan.normalize_rev(from).map(|from| (plan, from))
    }
}

/// The gain of a grain at `pos`: a short fade in at the start and out at the end of `[start, end)`.
pub fn grain_gain(pos: f64, start: f64, end: f64, fade_frames: f64) -> f32 {
    let fade = fade_frames.max(1.0).min((end - start) * 0.5);
    if fade <= 0.0 {
        return 1.0;
    }
    let edge = (pos - start).min(end - pos);
    (edge / fade).clamp(0.0, 1.0) as f32
}
