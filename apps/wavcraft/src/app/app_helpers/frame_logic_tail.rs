//! Second half of per-frame update logic (polling, autosave, and control channel).

use crate::app::*;

impl WaveApp {
    /// Continue per-frame polling, autosave tracking, playlist ticks, and control requests.
    pub(in crate::app) fn app_frame_logic_tail(&mut self, ctx: &egui::Context) {
        self.diag.poll();
        self.sync_input();
        let (peaks, energy) = self.meter_peaks();
        self.meters.update(peaks, energy);
        self.finish_match(ctx);
        self.poll_mic_check();
        if self.meters.animating() || self.matcher.animating() || self.player.is_playing() {
            ctx.request_repaint();
        }
        if self.input.is_open() || self.mic.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
        self.stats.poll();
        self.poll_hidden_scans();
        self.poll_transcript();
        self.track_transcript_word();
        self.recovery.poll();
        let unsaved = self.unsaved();
        self.recovery.configure(self.settings.autosave_enabled, self.settings.autosave_interval_secs);
        self.recovery.track(self.editor.as_ref(), &self.doc_path, self.kept_type, unsaved, ctx);
        self.report_autosave(ctx);
        self.batch.poll();
        self.sync_ab();
        self.playlist_ui.tick(&mut self.player);
        if self.playlist_ui.running() {
            ctx.request_repaint();
        }
        while let Some(req) = self.control.as_ref().and_then(|rx| rx.try_recv().ok()) {
            if let Some(rest) = req.line.strip_prefix("MICCHECK") {
                // The answer comes when the time is up, not now.
                self.start_mic_check(rest.trim(), req.reply);
                continue;
            }
            // `VIDEO frame` is answered when the worker has the picture, not before. With a
            // multitrack session holding video clips the time is a session time (f129): the
            // picture comes from the clip under it, at the time into that clip's movie.
            if let Some(arg) = req.line.strip_prefix("VIDEO frame")
                && let Some(mt) = self.mtv.mt.as_mut().filter(|m| m.has_video())
                && let Ok(secs) = arg.trim().parse::<f64>()
            {
                let _ = mt.set_playhead(secs);
                match mt.video_at(secs) {
                    Some(shot) => {
                        self.sync_session_video(&shot.path, ctx);
                        if let Some(v) = self.video.as_mut() {
                            let seq = v.request(shot.movie_secs, true);
                            self.video_waiters.add(seq, req.reply);
                        }
                    }
                    None => {
                        let _ = req.reply.send(format!("ERR no video clip at {secs} s"));
                    }
                }
                continue;
            }
            if let Some(arg) = req.line.strip_prefix("VIDEO frame") {
                match (arg.trim().parse::<f64>(), self.video.as_mut()) {
                    (Ok(secs), Some(v)) if secs.is_finite() => {
                        let seq = v.request(secs, true);
                        self.video_waiters.add(seq, req.reply);
                    }
                    (_, None) => {
                        let _ = req.reply.send("ERR no video attached".to_string());
                    }
                    _ => {
                        let _ = req.reply.send("ERR VIDEO frame <seconds>".to_string());
                    }
                }
                continue;
            }
            let answer = self.control_request(&req.line, ctx);
            if std::mem::take(&mut self.diag_wait) {
                // A scan under way answers this request when it ends (before the next frame draws it).
                self.diag.reply = Some(req.reply);
                continue;
            }
            let _ = req.reply.send(answer);
        }
        if let Some(v) = self.video.as_mut() {
            for (seq, text) in v.poll(ctx) {
                self.video_waiters.answer(seq, text);
            }
        }
    }
}
