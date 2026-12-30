//! Per-frame update logic delegated from [`eframe::App::logic`].

use crate::app::*;

impl WaveApp {
    /// Runs before every frame, and also while the window is hidden, minimised or covered.
    pub(in crate::app) fn app_frame_logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.frame_timer_begin();
        self.keeper.tick(ctx, frame);
        self.finish_opening();
        self.pump_open_queue(ctx);
        self.finish_appending(ctx);
        self.finish_inserting(ctx);
        if let Some(rx) = &self.profile_rx {
            match rx.try_recv() {
                Ok(names) => {
                    self.profile_rx = None;
                    let outcome = self.activate_setup(&names, &names);
                    log::info!("audio setup: {outcome:?}");
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
                Err(TryRecvError::Disconnected) => self.profile_rx = None,
            }
        }
        self.finish_rebuild();
        self.finish_job(ctx);
        self.finish_saving(ctx);
        self.check_drop_notice();
        self.finish_making(ctx);
        self.pump_save_all(ctx);
        self.pump_close_all();
        self.finish_batch();
        self.finish_integration(ctx);
        if self.rec.punch_waiting() {
            let at = self.player.is_playing().then(|| self.player.position());
            self.rec.punch_tick(at);
            ctx.request_repaint_after(std::time::Duration::from_millis(4));
        }
        if let Some(why) = self.rec.refresh() {
            log::warn!(target: "wavcraft", "recording: {why}");
            // A writer error is already shown by finish_recording; anything else (an unplugged
            // input) is said here, and the take it kept is named.
            if let Some(take) = self.finish_recording(true, ctx).filter(|t| t.error.is_none()) {
                self.error = Some(format!("{why}, take saved: {}", take.path.display()));
            }
        }
        if let Some(hint) = self.rec.take_hint(std::env::consts::OS) {
            self.notice = Some(hint);
        }
        if self.rec.max_reached() {
            log::info!(target: "wavcraft", "recording: the time limit is reached, stopping");
            self.finish_recording(true, ctx);
        }
        if let Some((fmt, max)) = self.quit_due() {
            self.start_timed(fmt, max);
        }
        if self.rec.is_active() || self.rec.is_armed() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        self.poll_transport();
        self.run_scrub();
        // Follow a change of the system's default output device (f48): reopen at the same place.
        if self.player.maintain() {
            self.restart_effect_preview_if_rate_changed();
        }
        // A VST3 plugin whose tail could not be cleared on a seek or restart (#931): say so.
        if let Some(why) = wavcraft_core::vst3::take_flush_errors().into_iter().next() {
            self.error = Some(why);
        }

        self.app_frame_logic_tail(ctx);
    }
}
