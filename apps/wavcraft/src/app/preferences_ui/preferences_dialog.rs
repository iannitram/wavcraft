//! Preferences dialog window rendering and commit/cancel handling.

use crate::app::*;

impl WaveApp {
    /// The Preferences dialog: a page list on the left, the page on the right.
    pub(in crate::app) fn preferences_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut page) = self.prefs else { return };
        if let Some(rx) = &self.devices_rx {
            match rx.try_recv() {
                Ok(d) => {
                    self.devices = d;
                    self.devices_rx = None;
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
                Err(TryRecvError::Disconnected) => self.devices_rx = None,
            }
        }
        if matches!(page, PrefPage::AutoSave | PrefPage::MediaCache) && self.prefs_usage.is_none() {
            self.prefs_usage = Some(self.session_usage());
        }
        let mut open = true;
        let mut action: Option<PrefAction> = None;
        let mut keep: Option<bool> = None; // Some(true): OK, Some(false): Cancel
        let dialog = Dialog::new("Preferences");
        dialog.window(ctx).open(&mut open).resizable(true).default_width(theme::metrics().preferences_dialog_width).show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                // The page list, framed, as Audition's.
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(theme::metrics().preferences_list_width);
                        for p in offered::pref_pages(&PrefPage::ALL, v1::RELEASE) {
                            ui.selectable_value(&mut page, p, p.title());
                        }
                    });
                });
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(page.heading()).strong());
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(theme::metrics().preferences_page_height).auto_shrink([false, true]).show(ui, |ui| {
                        self.preferences_page(ui, page, &mut action);
                    });
                });
            });
            ui.separator();
            keep = Buttons::ok_cancel().answer(ui);
        });
        if escape(ctx, dialog.layer()) {
            keep = Some(false);
        }
        self.prefs = Some(page);
        if !open {
            // The close box is Cancel, as in Audition.
            keep = Some(false);
        }
        let result = match action {
            Some(PrefAction::Set(key, value)) => {
                let r = self.pref_set(key, &value);
                self.prefs_usage = None;
                r
            }
            Some(PrefAction::LookPreset(t, lay, acc, sp)) => {
                self.settings.theme = t;
                self.settings.layout_style = lay;
                self.settings.ui_accent = acc;
                self.settings.waveform_colour = settings::WaveColour::Green;
                self.settings.colors = appearance::Colors::default();
                self.settings.spec_palette = sp;
                self.settings.ui_brightness = settings::DEFAULT_BRIGHTNESS;
                self.settings.ui_contrast = settings::DEFAULT_CONTRAST;
                self.save_settings()
            }
            Some(PrefAction::ChooseSessionFolder) => rfd::FileDialog::new()
                .set_directory(&self.sessions.path)
                .pick_folder()
                .map_or(Ok(()), |p| self.pref_set("session_folder", &p.to_string_lossy())),
            Some(PrefAction::ChooseRecordingsFolder) => {
                // Open the picker where the takes are kept now, if that folder exists; else the home folder.
                let shown = crate::recording::record_dir(self.settings.recordings_folder.as_deref()).ok().filter(|d| d.is_dir());
                let mut picker = rfd::FileDialog::new();
                if let Some(dir) = shown.or_else(dirs::home_dir) {
                    picker = picker.set_directory(dir);
                }
                picker.pick_folder().map_or(Ok(()), |p| self.pref_set("recordings_folder", &p.to_string_lossy()))
            }
            Some(PrefAction::Preset(verb, name)) => self.preset_do(verb, &name),
            Some(PrefAction::RefreshDevices) => {
                self.devices_rx = Some(crate::player::list_devices_in_background(self.settings.audio_host.clone()));
                Ok(())
            }
            Some(PrefAction::ClearMaps) => self.pref_set("output_map", "").and_then(|()| self.pref_set("input_map", "")),
            Some(PrefAction::ResetAll) => self.reset_preferences().map(|_| ()),
            Some(PrefAction::AskCleanup) => {
                self.prefs_confirm_cleanup = true;
                Ok(())
            }
            Some(PrefAction::CancelCleanup) => {
                self.prefs_confirm_cleanup = false;
                Ok(())
            }
            Some(PrefAction::CleanUp(days)) => {
                self.prefs_confirm_cleanup = false;
                self.cleanup_sessions(days);
                Ok(())
            }
            Some(PrefAction::RefreshUsage) => {
                self.prefs_usage = None;
                Ok(())
            }
            Some(PrefAction::SyncAll(on)) => {
                self.settings.sync.selection = on;
                self.settings.sync.zoom = on;
                self.settings.sync.playhead = on;
                self.save_settings()
            }
            None => Ok(()),
        };
        if let Err(e) = result {
            self.error = Some(e);
        }
        if let Some(k) = keep {
            self.close_preferences(k);
        }
    }
}
