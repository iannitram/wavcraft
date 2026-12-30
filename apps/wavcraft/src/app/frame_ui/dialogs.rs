//! Per-frame floating windows, modal dialogs, recovery prompts, and HUD rendering.

use crate::app::*;

impl WaveApp {
    /// Draws floating windows, modal dialogs, recovery prompts, rack, diagnostics, and HUD.
    pub(in crate::app) fn frame_ui_dialogs(&mut self, ctx: &egui::Context) {
        self.floating_windows(ctx);
        self.keep_freq_axis(ctx);
        self.insert_silence_dialog(ctx);
        self.convert_dialogs(ctx);
        self.shortcut_dialog_ui(ctx);
        self.new_audio_dialog(ctx);
        self.tempo_dialog(ctx);
        self.effect_dialog_ui(ctx);
        self.mic_check_dialog(ctx);
        self.preferences_dialog(ctx);
        match self.recovery.show(ctx) {
            Some(Choice::Recover(i)) => {
                if let Err(e) = self.recover_session(i, ctx) {
                    self.error = Some(e);
                }
            }
            Some(Choice::Discard(i)) => {
                if let Err(e) = self.discard_recovery(i) {
                    self.error = Some(e);
                }
            }
            Some(Choice::RecoverTake(i)) => {
                if let Err(e) = self.recover_take(i, ctx) {
                    self.error = Some(e);
                }
            }
            Some(Choice::DiscardTake(i)) => {
                if let Err(e) = self.discard_take(i) {
                    self.error = Some(e);
                }
            }
            None => {}
        }
        self.rack_ui(ctx);
        self.diagnostics_ui(ctx);
        self.raw_import_dialog(ctx);
        self.mix_paste_dialog(ctx);
        self.custom_fps_dialog(ctx);
        self.clear_history_prompt(ctx);
        self.delete_prompt(ctx);
        self.reset_prefs_prompt(ctx);
        self.about_window(ctx);
        self.shortcut_help_window(ctx);
        self.metadata_display_dialog(ctx);
        self.batch.ui(ctx);
        self.draw_hud(ctx);
    }
}
