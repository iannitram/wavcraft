//! Core playback lifecycle: starting, scrubbing grains, restarting, pausing, resuming and stopping.

use std::sync::atomic::Ordering;

use wavcraft_core::transport::Plan;

use super::super::state::Command;
use super::super::{Held, Player};
use super::MIN_SPEED;

impl Player {
    /// Play `[from, to)` in file frames. Without a working output (none at start-up, or one that
    /// has since failed) the device is tried again first; if there still is none, nothing starts,
    /// so the playhead does not sit there "playing" with no callback to move it.
    pub fn play(&mut self, from: usize, to: usize) {
        self.start(&Plan::new(from as f64, to as f64), from as f64);
    }

    /// Play `plan` from file frame `from` at normal speed. Returns whether it started (it does
    /// not when there is no output, nothing in the plan, or `from` is past its end).
    pub fn start(&mut self, plan: &Plan, from: f64) -> bool {
        self.wraps_base.store(0, Ordering::Relaxed);
        let lead = self.count_in_frames();
        self.begin_play(*plan, from, false, 1.0, false, lead)
    }

    /// Play a short scrub grain: `plan` from `from` at `speed` (negative runs backward), with
    /// faded ends. Replaces whatever was playing.
    pub fn grain(&mut self, plan: &Plan, from: f64, speed: f64) -> bool {
        self.wraps_base.store(0, Ordering::Relaxed);
        self.begin_play(*plan, from, speed < 0.0, speed.abs().max(MIN_SPEED), true, 0.0)
    }

    fn begin_play(&mut self, plan: Plan, from: f64, rev: bool, speed: f64, grain: bool, lead: f64) -> bool {
        if self.is_muted() {
            return false;
        }
        *self.held.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if !self.has_output() || self.failed() {
            self.reopen();
        }
        if !self.has_output() {
            return false;
        }
        let generation = self.shared.start_plan(plan, from, rev, speed, grain);
        if lead > 0.0 {
            // Before the command: the ring is primed (and the audio sounds) only after it.
            self.shared.set_count_in(generation, lead);
        }
        let started = self.shared.snapshot().playing;
        if started {
            let _ = self.commands.send(Command::Play { generation });
        }
        started
    }

    /// Start a new play from where the current one is (a change that the ring cannot follow: a
    /// seek, another plan, the other direction).
    pub(super) fn restart(&mut self, plan: Plan, from: f64, rev: bool, speed: f64, grain: bool) -> bool {
        let now = self.shared.snapshot();
        self.wraps_base.fetch_add(now.wraps(), Ordering::Relaxed);
        self.begin_play(plan, from, rev, speed, grain, 0.0)
    }

    /// Stop where it is, keeping the place and the plan for [`Player::resume`].
    pub fn pause(&self) {
        let now = self.shared.snapshot();
        if now.playing {
            *self.held.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(Held { plan: now.plan, pos: now.file_position(), rev: now.rev, speed: now.speed, grain: now.grain });
        }
        self.shared.halt();
    }

    /// Carry on from the place `pause` left. False when there is nothing to resume.
    pub fn resume(&mut self) -> bool {
        let held = self.held.lock().unwrap_or_else(|e| e.into_inner()).take();
        let Some(h) = held else { return false };
        // The paused play's loop passes are kept; the new play counts from zero.
        let base = self.wraps_base.load(Ordering::Relaxed);
        let ok = self.begin_play(h.plan, h.pos, h.rev, h.speed, h.grain, 0.0);
        self.wraps_base.store(base, Ordering::Relaxed);
        ok
    }

    pub fn stop(&self) {
        *self.held.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.shared.halt();
    }
}
