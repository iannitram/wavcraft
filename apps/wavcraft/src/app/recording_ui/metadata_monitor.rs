//! Panel menu items, metadata display dialog, input monitoring, and record offset helpers.

use crate::app::*;

impl WaveApp {
    /// Run a panel's menu item (A048). Close Panel and Maximize are the window's own commands (the
    /// tab's right-click menu runs the same ones); a panel's own items run here.
    pub(in crate::app) fn run_panel_item(&mut self, panel: &str, item: &str) -> Result<(), String> {
        let maximized = self.layout.maximized(&self.panels) == Some(panel);
        if !panels::menu(panel, maximized).iter().any(|i| i.id == item) {
            return Err(if panels::by_id(panel).is_some() {
                format!("panel {panel:?} has no menu item {item:?}")
            } else {
                format!("no panel with the id {panel:?}")
            });
        }
        match item {
            "close" => {
                self.close_panel(panel);
                Ok(())
            }
            "maximize" => {
                self.layout.apply_command(&mut self.panels, &format!("maximize {panel}"))?;
                self.save_panels();
                Ok(())
            }
            "clear_history" => {
                if self.editor.as_ref().is_some_and(|e| e.history.steps().len() > 1) {
                    self.confirm_clear_history = true;
                    Ok(())
                } else {
                    Err("there is no history to clear".into())
                }
            }
            "metadata_display" => {
                self.metadata_dialog = true;
                Ok(())
            }
            _ => Err(format!("menu item {item:?} is not implemented")),
        }
    }

    /// Show or hide a metadata column in file-listing panels and persist the preference.
    pub(in crate::app) fn set_metadata_field(&mut self, f: MetadataField, on: bool) {
        self.metadata.set(f, on);
        self.settings.metadata_fields = Some(self.metadata.ids());
        if let Err(e) = self.save_settings() {
            self.notice = Some(e);
        }
    }

    /// The Metadata Display dialog: which fields file-listing panels show.
    pub(in crate::app) fn metadata_display_dialog(&mut self, ctx: &egui::Context) {
        if !self.metadata_dialog {
            return;
        }
        let mut changes = Vec::new();
        let mut done = false;
        let cancelled = Dialog::new("Metadata Display").cancelable(ctx, |ui| {
            for &f in MetadataField::ALL {
                let mut on = self.metadata.shows(f);
                if ui.checkbox(&mut on, f.label()).changed() {
                    changes.push((f, on));
                }
            }
            done = Buttons::default().cancel(tr("button.close")).show(ui).is_some();
        });
        done |= cancelled;
        for (f, on) in changes {
            self.set_metadata_field(f, on);
        }
        if done {
            self.metadata_dialog = false;
        }
    }

    /// Hear the take's input through the output when it is being monitored (C025); say so if the
    /// output cannot (the take is recorded either way).
    pub(in crate::app) fn attach_monitor(&mut self) {
        let Some(m) = self.rec.monitor_for_output() else { return };
        if let Err(why) = self.player.set_monitor(Some(m)) {
            log::warn!(target: "wavcraft", "recording: {why}");
            self.rec.set_monitor_audible(false);
            self.notice = Some(why);
        }
    }

    /// The record offset preference (C010) in milliseconds. A negative `record_offset_ms` (later
    /// is positive) cannot shift a take's start, so it counts as 0 here.
    pub(in crate::app) fn offset_ms(&self) -> u32 {
        self.settings.record_offset_ms.clamp(0, rec_edit::MAX_OFFSET_MS as i32) as u32
    }

    /// The record offset for a take that just ended (C010). Returns (ms, frames at `rate`).
    pub(in crate::app) fn record_offset(&mut self, rate: u32) -> (u32, u64) {
        let ms = self.offset_ms();
        let frames = rec_edit::offset_frames(ms, rate);
        let reported = self.rec.last_reported_latency_us().map_or_else(|| "none".to_string(), |us| format!("{} ms", (us + 500) / 1000));
        log::info!(target: "wavcraft", "record offset {ms} ms = {frames} frames at {rate} Hz (the device reported {reported})");
        self.rec.last_offset = Some((ms, frames));
        (ms, frames)
    }
}
