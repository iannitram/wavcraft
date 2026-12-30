//! Playhead stepping, scrubbing, pause/resume/stop transport control, and live polling.

use crate::app::*;

impl WaveApp {
    /// Rewind (`dir` -1) or Fast Forward (1) one step: the playhead while playing, else the cursor.
    pub(in crate::app) fn step_playhead(&mut self, dir: i8) {
        self.ab_leave_before_for_new_play();
        let Some(doc) = &self.doc else { return };
        let (frames, step) = (doc.frames() as i64, (transport::STEP_SECS * f64::from(doc.sample_rate())) as i64);
        let delta = i64::from(dir) * step;
        if self.transport.mode == Mode::Stopped {
            let from = if dir < 0 { self.selection.start() } else { self.selection.end() } as i64;
            self.selection = Selection::at((from + delta).clamp(0, frames) as usize);
            self.head_scrub.pos = None;
        } else {
            self.player.seek((self.player.position() as i64 + delta).clamp(0, frames) as f64);
        }
    }

    /// Move Playhead to Previous / Next (C5.3): the stops are the marker starts and the two edges of
    /// the selection, searched from where the playhead is. While playing or paused the play seeks
    /// there; when stopped the drawn playhead moves (`head_scrub.pos`) and the selection stays.
    pub(in crate::app) fn move_playhead(&mut self, next: bool) {
        self.ab_leave_before_for_new_play();
        let Some(doc) = self.doc.as_ref() else { return };
        let frames = doc.frames() as u64;
        // The markers the window shows are the open editor's current state.
        let marker_starts: Vec<u64> = match self.editor.as_ref() {
            Some(e) => e.history.current().markers().iter().map(|m| m.start).collect(),
            None => doc.state.markers().iter().map(|m| m.start).collect(),
        };
        let here = if self.playhead_live() { self.player.position() } else { self.head_scrub.pos.unwrap_or(self.selection.start()) };
        let from = here as u64;
        let stops = marker_starts.into_iter().chain([self.selection.start() as u64, self.selection.end() as u64]);
        let target = if next { stops.filter(|&s| s > from).min() } else { stops.filter(|&s| s < from).max() };
        let Some(target) = target.filter(|&t| t <= frames) else { return };
        if self.playhead_live() {
            self.player.seek(target as f64);
            self.view.reveal(target as f64, self.editor_width, frames as usize);
        } else {
            self.head_scrub.pos = Some(target as usize);
        }
    }

    /// Play the grain for the playhead the drag has reached, and finish a drag that ended.
    pub(in crate::app) fn run_scrub(&mut self) {
        if let Some(frame) = self.head_scrub.pending.take() {
            self.scrub_to(frame);
        }
        if self.head_scrub.ended {
            self.head_scrub.ended = false;
            self.scrub_end();
        }
    }

    /// Scrub: put the playhead at `frame` and play a short grain there, at the speed of the drag.
    pub(in crate::app) fn scrub_to(&mut self, frame: usize) {
        self.ab_leave_before_for_new_play();
        let Some(doc) = &self.doc else { return };
        let (frames, rate) = (doc.frames(), doc.sample_rate());
        if self.transport.mode != Mode::Stopped {
            self.stop_play();
        }
        let frame = frame.min(frames);
        let speed = self.head_scrub.tracker.touch(frame as f64, self.clock.elapsed().as_secs_f64(), rate);
        self.head_scrub.pos = Some(frame);
        self.head_scrub.speed = speed;
        if let Some((plan, from)) = transport::grain_plan(frame as f64, speed, rate, frames) {
            self.player.grain(&plan, from, speed);
        }
    }

    /// The drag is over: with nothing selected the cursor stays where the playhead was left.
    pub(in crate::app) fn scrub_end(&mut self) {
        if let Some(p) = self.head_scrub.pos.take()
            && self.selection.is_empty()
        {
            self.selection = Selection::at(p);
        }
        self.head_scrub.tracker.end();
        self.head_scrub.dragging = false;
    }

    /// Pause active playback, or resume if already paused.
    pub(in crate::app) fn pause_play(&mut self) {
        match self.transport.mode {
            Mode::Playing => {
                self.player.pause();
                self.transport.mode = Mode::Paused;
            }
            Mode::Paused => self.resume_play(),
            Mode::Stopped => {}
        }
    }

    /// Resume paused playback at the shuttle or normal speed.
    pub(in crate::app) fn resume_play(&mut self) {
        let shuttle_speed = self.shuttle_speed();
        self.player.set_speed(if self.transport.shuttle.active() { shuttle_speed } else { 1.0 });
        if self.player.resume() {
            self.transport.mode = Mode::Playing;
        } else {
            self.stop_play();
        }
    }

    /// Stop. With nothing selected the cursor returns to where play started, or stays where
    /// playback stopped when Return to Start Position is off.
    pub(in crate::app) fn stop_play(&mut self) {
        let was = self.transport.mode;
        let at = self.player.position();
        self.halt_play();
        if was != Mode::Stopped && self.selection.is_empty() {
            let frames = self.doc.as_ref().map_or(0, Document::frames);
            self.selection = Selection::at(self.transport.cursor_after_stop(at).min(frames));
        }
    }

    /// Notice when playback has run out by itself.
    pub(in crate::app) fn poll_transport(&mut self) {
        if self.transport.mode == Mode::Playing && !self.player.is_playing() {
            self.stop_play();
        }
    }

    /// Whether a playhead is shown and moves: playing or paused (stopped, the cursor stands for it).
    pub(in crate::app) fn playhead_live(&self) -> bool {
        self.player.is_playing() || self.transport.mode == Mode::Paused
    }
}
