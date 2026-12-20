//! Per-frame raw mouse-wheel event accumulator.

use super::types::WheelMods;

/// Wheel input gathered from one frame's raw events: notches up (positive) and to the right, with
/// the modifiers held. `line` deltas count one notch each; `point` deltas (trackpads and smooth
/// wheels) count `points_per_notch` points as a notch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelInput {
    pub notches: f32,
    pub sideways: f32,
    pub mods: WheelMods,
}

impl WheelInput {
    /// Add one wheel event. A Shift wheel that the platform already turned sideways (macOS does)
    /// is turned back, so Shift+wheel means the same everywhere.
    pub fn add(&mut self, dx: f32, dy: f32, mods: WheelMods) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        let (dx, dy) = if mods.shift && dy == 0.0 { (0.0, dx) } else { (dx, dy) };
        self.notches += dy;
        self.sideways -= dx;
        self.mods = mods;
    }

    pub fn is_empty(&self) -> bool {
        self.notches == 0.0 && self.sideways == 0.0
    }
}
