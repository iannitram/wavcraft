//! Live transport adjustments: playback speed, plan replacement, seeking and looping.

use wavcraft_core::transport::Plan;

use super::super::Player;
use super::MIN_SPEED;

impl Player {
    /// Change the speed (negative: backward), taking effect at once while playing. Turning round
    /// starts a new play from the same place.
    pub fn set_speed(&mut self, speed: f64) {
        if !speed.is_finite() || speed == 0.0 {
            return;
        }
        let (rev, mag) = (speed < 0.0, speed.abs().max(MIN_SPEED));
        if let Some(h) = self.held.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            h.rev = rev;
            h.speed = mag;
        }
        let now = self.shared.snapshot();
        if now.playing && now.rev != rev {
            self.restart(now.plan, now.file_position(), rev, mag, now.grain);
        } else {
            self.shared.set_speed(mag, rev);
        }
    }

    /// The speed, negative when going backward.
    pub fn speed(&self) -> f64 {
        if let Some(h) = *self.held.lock().unwrap_or_else(|e| e.into_inner()) {
            return if h.rev { -h.speed } else { h.speed };
        }
        let now = self.shared.snapshot();
        if now.rev { -now.speed } else { now.speed }
    }

    /// Swap the plan while playing or paused, keeping the place (a shuttle that changes direction
    /// needs the other half of the file).
    pub fn replace_plan(&mut self, plan: &Plan) {
        if let Some(h) = self.held.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            h.plan = *plan;
            return;
        }
        let now = self.shared.snapshot();
        if now.playing {
            self.restart(*plan, now.file_position(), now.rev, now.speed, false);
        }
    }

    /// Move the play position (Rewind / Fast Forward while playing or paused).
    pub fn seek(&mut self, frame: f64) {
        if !frame.is_finite() {
            return;
        }
        let frame = frame.max(0.0);
        if let Some(h) = self.held.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            h.pos = frame;
            return;
        }
        let now = self.shared.snapshot();
        if now.playing {
            self.restart(now.plan, frame, now.rev, now.speed, now.grain);
        }
    }

    /// Loop on or off, taking effect at once while playing.
    pub fn set_looping(&mut self, on: bool) {
        if let Some(h) = self.held.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            h.plan.looping = on;
            return;
        }
        let mut plan = self.shared.snapshot().plan;
        plan.looping = on;
        self.replace_plan(&plan);
    }
}
