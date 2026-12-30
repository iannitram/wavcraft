//! Fade processing and effects rack application, UI, and syncing.

use crate::app::*;

impl WaveApp {
    /// Apply a fade handle gesture to its range as one undo step (E1.2). The selection is left
    /// as it was, so the handles stay where they are.
    pub(in crate::app) fn run_fade(&mut self, gesture: &wavcraft_core::fade_handles::FadeGesture, ctx: &egui::Context) -> Result<bool, String> {
        if self.saving.is_some() {
            return Err("wait for the save to finish".to_string());
        }
        if self.running.is_some() {
            return Err("wait for the background job to finish, or cancel it".to_string());
        }
        let call = crate::fade_drag::effect_call(gesture);
        let Some(index) = wavcraft_core::effects::all().iter().position(|e| e.id() == call.id) else {
            return Err(format!("no effect {}", call.id));
        };
        let Ok(index) = u16::try_from(index) else { return Err(format!("no effect {}", call.id)) };
        let Some(editor) = self.editor.as_mut() else { return Err("no file is open".to_string()) };
        match editor.run_effect(index, vec![f64::from(call.curve_param)], call.range) {
            Ok(out) => {
                self.notice = out.message;
                self.error = None;
                if out.doc_changed {
                    self.rebuild(ctx);
                }
                Ok(out.doc_changed)
            }
            Err(e) => {
                log::warn!(target: "wavcraft", "Fade: {e}");
                self.error = Some(format!("Fade: {e}"));
                Err(format!("Fade: {e}"))
            }
        }
    }

    /// Process the selection (the whole file when none) through the Effects Rack as one step,
    /// then reset the rack to bypass (f31). Returns whether the document changed.
    pub(in crate::app) fn apply_rack(&mut self, ctx: &egui::Context) -> Result<bool, String> {
        if self.saving.is_some() {
            return Err("wait for the save to finish".to_string());
        }
        if self.running.is_some() {
            return Err("wait for the background job to finish, or cancel it".to_string());
        }
        let sel = self.selection_range();
        let Some(editor) = self.editor.as_mut() else { return Err("no file is open".to_string()) };
        if !self.rack.config.is_active() {
            return Err("the Effects Rack has nothing switched on".to_string());
        }
        match editor.run_rack(&self.rack.config, sel) {
            Ok(out) => {
                self.error = None;
                self.notice = out.message;
                if out.doc_changed {
                    self.rack.config.bypass();
                    self.rebuild(ctx);
                }
                Ok(out.doc_changed)
            }
            Err(e) => {
                let why = format!("Effects Rack: {e}");
                log::warn!(target: "wavcraft", "{why}");
                self.error = Some(why.clone());
                Err(why)
            }
        }
    }

    /// Poll the rack's VST3 scan, carry out what the docked Effects Rack panel asked for, and keep
    /// the player's copy of the rack current.
    pub(in crate::app) fn rack_ui(&mut self, ctx: &egui::Context) {
        self.rack.poll_scan();
        for request in std::mem::take(&mut self.rack.requests) {
            match request {
                Request::EditSlot(i) => {
                    self.stop_effect_preview();
                    self.effect_dialog = self.rack.dialog_for(i);
                }
                Request::TogglePlay => self.toggle_play(),
                Request::Apply => {
                    let _ = self.apply_rack(ctx);
                }
            }
        }
        self.sync_rack();
    }

    /// Hand the player the rack when it differs from the one it has.
    pub(in crate::app) fn sync_rack(&mut self) {
        if self.rack.pushed.as_ref() != Some(&self.rack.config) {
            match self.player.set_rack(&self.rack.config) {
                Ok(()) => self.rack.pushed = Some(self.rack.config.clone()),
                Err(why) => {
                    log::warn!(target: "wavcraft", "Effects Rack: {why}");
                    self.error = Some(format!("Effects Rack: {why}"));
                    self.rack.pushed = Some(self.rack.config.clone());
                }
            }
        }
    }
}
