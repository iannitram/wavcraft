//! `MtView` transport, playhead navigation, and timeline zoom methods.

use super::super::state::{MtView, note};
use super::record::{start_recording, stop_recording, stop_result};
use super::timecode::format_mt_timecode;

impl MtView {
    /// Hot-swap the playing session snapshot immediately if Multitrack playback is active and
    /// anything in the session changed.
    pub fn sync_live_playback(&mut self) {
        if let Some(mt) = &self.mt {
            self.transport.sync_live(mt);
        }
    }

    pub fn is_playing(&self) -> bool {
        self.transport.is_playing()
    }

    pub fn is_recording(&self) -> bool {
        self.recorder.is_some()
    }

    pub fn playhead_secs(&self) -> f64 {
        let Some(mt) = &self.mt else { return 0.0 };
        if self.transport.is_playing() { self.transport.position() as f64 / f64::from(mt.rate().max(1)) } else { mt.playhead_seconds() }
    }

    pub fn timecode_text(&self) -> String {
        format_mt_timecode(self.playhead_secs())
    }

    pub fn toggle_play(&mut self) {
        let Some(mt) = &mut self.mt else { return };
        if self.transport.is_playing() {
            let at = self.transport.position() as f64 / f64::from(mt.rate().max(1));
            self.transport.stop();
            let _ = mt.set_playhead(at);
        } else if mt.session.content_end() > 0 {
            let start = mt.session.edit.playhead.max(0);
            let end = mt.session.content_end();
            self.transport.play(mt, if start < end { start } else { 0 });
        }
    }

    pub fn stop(&mut self) {
        if self.recorder.is_some() {
            self.toggle_record();
            return;
        }
        self.transport.stop();
    }

    pub fn toggle_record(&mut self) {
        let Some(mt) = &mut self.mt else { return };
        let mut failure = None;
        if self.recorder.is_some() {
            note(&mut failure, stop_recording(&mut self.recorder, mt, &mut self.transport).and_then(|(n, f)| stop_result(n, &f)).map(|_| ()));
        } else {
            let at = mt.playhead_seconds();
            note(&mut failure, start_recording(&mut self.recorder, mt, &mut self.transport, &self.take_dir, at));
        }
        if failure.is_some() {
            self.message = failure;
        }
    }

    pub fn go_start(&mut self) {
        if let Some(mt) = &mut self.mt {
            let _ = mt.set_playhead(0.0);
        }
        self.scroll_x = 0.0;
    }

    pub fn go_end(&mut self) {
        if let Some(mt) = &mut self.mt {
            let end = mt.end_seconds();
            let _ = mt.set_playhead(end);
        }
    }

    pub fn zoom_in(&mut self) {
        self.px_per_sec = (self.px_per_sec * 1.4).clamp(4.0, 600.0);
    }

    pub fn zoom_out(&mut self) {
        self.px_per_sec = (self.px_per_sec / 1.4).clamp(4.0, 600.0);
    }

    pub fn zoom_fit(&mut self) {
        if let Some(mt) = &self.mt {
            let total = (mt.end_seconds() + 10.0).max(30.0) as f32;
            let lane_w = self.last_lane_width.max(200.0);
            self.px_per_sec = (lane_w / total).clamp(4.0, 600.0);
            self.scroll_x = 0.0;
        }
    }

    pub fn selection_and_view_secs(&self) -> (Option<(f64, f64)>, (f64, f64)) {
        let Some(mt) = &self.mt else { return (None, (0.0, 0.0)) };
        let v0 = f64::from((self.scroll_x / self.px_per_sec.max(1.0)).max(0.0));
        let v1 = v0 + f64::from(self.last_lane_width.max(1.0) / self.px_per_sec.max(1.0));
        (mt.selection_seconds(), (v0, v1))
    }
}
