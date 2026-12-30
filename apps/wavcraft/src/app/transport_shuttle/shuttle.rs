//! Pre/post-roll frame math and JKL shuttle ladder, keys, apply, and nudge release.

use crate::app::*;

impl WaveApp {
    /// Pre-roll or post-roll as frames: nothing while the option is off.
    pub(in crate::app) fn roll_frames(&self, secs: f64, rate: u32) -> usize {
        if self.transport.roll { (secs.max(0.0) * f64::from(rate)) as usize } else { 0 }
    }

    /// The speeds the J and L keys step through (the `jkl_speed_steps` preference).
    pub(in crate::app) fn shuttle_ladder(&self) -> Vec<f64> {
        transport::shuttle_ladder(self.settings.jkl_speed_steps())
    }

    /// The shuttle's signed speed now.
    pub(in crate::app) fn shuttle_speed(&self) -> f64 {
        self.transport.shuttle.speed_in(&self.shuttle_ladder())
    }

    /// The JKL keys (`key` is `'j'`, `'k'` or `'l'`); `k_held` is true for K+J and K+L.
    pub(in crate::app) fn shuttle_key(&mut self, key: char, k_held: bool) {
        if self.doc.is_none() {
            return;
        }
        let top = self.shuttle_ladder().len();
        match (key, k_held) {
            ('k', _) => {
                self.transport.shuttle.stop();
                self.stop_play();
            }
            ('l', true) => self.transport.shuttle.nudge_held(1),
            ('j', true) => self.transport.shuttle.nudge_held(-1),
            ('l', false) => self.transport.shuttle.forward_in(top),
            ('j', false) => self.transport.shuttle.backward_in(top),
            _ => return,
        }
        self.apply_shuttle();
    }

    /// Make the player run at the shuttle's speed, starting it if it is stopped.
    pub(in crate::app) fn apply_shuttle(&mut self) {
        let speed = self.shuttle_speed();
        if speed == 0.0 {
            return;
        }
        self.ab_leave_before_for_new_play();
        let Some(doc) = &self.doc else { return };
        let (frames, backward, looping) = (doc.frames(), speed < 0.0, self.transport.looping);
        self.head_scrub.pos = None;
        let sel = self.selection.start()..self.selection.end();
        match self.transport.mode {
            Mode::Stopped => {
                let Some((plan, from)) = transport::shuttle_plan(&sel, self.selection.start(), frames, looping, backward) else {
                    self.transport.shuttle.stop();
                    self.notice = Some("Nothing to play that way from here".to_string());
                    return;
                };
                self.transport.auto_scroll = true;
                if self.player.start(&plan, from) {
                    self.transport.mode = Mode::Playing;
                    self.transport.play_start = self.selection.start();
                    self.player.set_speed(speed);
                }
            }
            Mode::Playing | Mode::Paused => {
                // The whole file (or the selection) so it can run either way from here.
                if let Some((plan, _)) = transport::shuttle_plan(&sel, self.player.position(), frames, looping, backward) {
                    self.player.replace_plan(&plan);
                }
                if self.transport.mode == Mode::Paused {
                    self.resume_play();
                } else {
                    self.player.set_speed(speed);
                }
            }
        }
    }

    /// K+J / K+L let go: the crawl ends and the playhead stays where it is.
    pub(in crate::app) fn release_nudge(&mut self) {
        self.hold.ctl_nudge = false;
        if self.transport.shuttle.nudge != 0 {
            self.transport.shuttle.stop();
            self.pause_play();
        }
    }
}
