//! Preference reset prompt, About dialog, and keyboard shortcuts help window.

use crate::app::*;

impl WaveApp {
    /// Show the confirmation dialog for restoring preference defaults.
    pub(in crate::app) fn reset_prefs_prompt(&mut self, ctx: &egui::Context) {
        if !self.confirm_reset_prefs {
            return;
        }
        let mut choice = None;
        let cancelled = Dialog::new("Restore Preference Defaults").cancelable(
            ctx, |ui| {
                ui.label(
                    "Put your settings back to the defaults? Your custom keyboard shortcuts are kept. The old settings file is kept beside the new one as settings.txt.reset-N.",
                );
                choice = Buttons::default().confirm(tr("button.restore_defaults")).cancel(tr("button.cancel")).answer(ui);
            });
        if cancelled {
            choice = Some(false);
        }
        if let Some(yes) = choice {
            self.confirm_reset_prefs = false;
            if yes && let Err(e) = self.reset_preferences() {
                self.error = Some(e);
            }
        }
    }

    /// Show the About WavCraft window with version and third-party notices.
    pub(in crate::app) fn about_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_about;
        Dialog::new("About WavCraft")
            .window(ctx)
            .resizable(true)
            .open(&mut open)
            .default_size(vec2(theme::metrics().about_dialog_width, theme::metrics().about_dialog_height))
            .show(ctx, |ui| {
                ui.heading("WavCraft");
                ui.label(format!("Version {} (commit {})", env!("CARGO_PKG_VERSION"), env!("WAVCRAFT_COMMIT")));
                ui.label("WavCraft is free software built on the open-source libraries below, each under its own licence.");
                ui.separator();
                ui.strong("Third-party notices");
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(crate::notices::TEXT).monospace().size(theme::metrics().text_small))
                            .wrap_mode(egui::TextWrapMode::Extend),
                    );
                });
            });
        self.show_about = open;
    }

    /// Show the keyboard shortcuts help window.
    pub(in crate::app) fn shortcut_help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_shortcuts;
        Dialog::new("Keyboard Shortcuts")
            .window(ctx)
            .resizable(true)
            .open(&mut open)
            .default_size(vec2(theme::metrics().shortcuts_dialog_width, theme::metrics().shortcuts_dialog_height))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| shortcut_help_content(ui, cfg!(target_os = "macos")));
            });
        self.show_shortcuts = open;
    }
}
