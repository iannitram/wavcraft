//! Playback transport controls, audio replacement across edits, speed/seek/pause/resume and metering queries.

use std::sync::atomic::Ordering;

use wavcraft_core::DocState;
use wavcraft_core::doc::span::EditSpan;
use wavcraft_core::transport::Plan;

use super::state::Command;
use super::{Held, Player};

impl Player {
    /// Hand over the document to play (stops playback). Nothing is copied: the read-ahead thread
    /// reads it from the store as it plays.
    pub fn set_audio(&self, doc: Option<DocState>) {
        self.stop();
        let _ = self.commands.send(Command::Document(doc));
    }

    /// Hand over an edited document while it plays (f48). `span` says what the edit replaced (see
    /// [`EditSpan::between`]): the play's position, its end and its skipped part move across it,
    /// and a play that is running goes on from the same place in the music. A paused play keeps
    /// its place the same way. The restart takes a new generation, so a callback that began before
    /// the edit cannot write the old position back (#376).
    pub fn replace_audio(&mut self, doc: Option<DocState>, span: &EditSpan) {
        let Some(doc) = doc else {
            self.set_audio(None);
            return;
        };
        let paused = {
            let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
            match held.as_mut() {
                Some(h) => {
                    h.plan = map_plan(h.plan, span);
                    h.pos = map_frame(h.pos, span);
                    true
                }
                None => false,
            }
        };
        if paused {
            let _ = self.commands.send(Command::Document(Some(doc)));
            return;
        }
        let now = self.shared.snapshot();
        if !now.playing {
            self.stop();
            let _ = self.commands.send(Command::Document(Some(doc)));
            return;
        }
        // The new audio goes to the read-ahead thread before the restart's `Play`, so the ring is
        // primed from it.
        let _ = self.commands.send(Command::Document(Some(doc)));
        let from = map_frame(now.file_position(), span);
        if !self.restart(map_plan(now.plan, span), from, now.rev, now.speed, now.grain) {
            self.shared.halt();
        }
    }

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
    fn restart(&mut self, plan: Plan, from: f64, rev: bool, speed: f64, grain: bool) -> bool {
        let now = self.shared.snapshot();
        self.wraps_base.fetch_add(now.wraps(), Ordering::Relaxed);
        self.begin_play(plan, from, rev, speed, grain, 0.0)
    }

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

    /// The plan being played, or `None` when nothing is playing (a pause or a stop has none).
    pub fn playing_plan(&self) -> Option<Plan> {
        let now = self.shared.snapshot();
        now.playing.then_some(now.plan)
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

/// A file frame moved across an edit (non-finite values stay as they are).
fn map_frame(frame: f64, span: &EditSpan) -> f64 {
    if frame.is_finite() { span.map_position(frame) } else { frame }
}

/// The plan with its end, skipped part and start moved across an edit.
fn map_plan(plan: Plan, span: &EditSpan) -> Plan {
    Plan {
        start: map_frame(plan.start, span),
        end: map_frame(plan.end, span),
        skip_start: map_frame(plan.skip_start, span),
        skip_end: map_frame(plan.skip_end, span),
        ..plan
    }
}

/// The slowest play speed (a crawl); anything below is raised to it.
const MIN_SPEED: f64 = 0.05;
