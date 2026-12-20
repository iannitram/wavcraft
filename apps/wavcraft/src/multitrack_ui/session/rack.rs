//! Track and Clip Effects Rack integration on `MtView`.

use wavcraft_core::multitrack::soundcraft_model::ClipId;

use crate::mt_rack::MtRackAction;

use super::super::menu::{MtRequest, MtSnapshot};
use super::super::state::MtView;

impl MtView {
    /// Draw the Multitrack Track / Clip Effects Rack inside the docked Effects Rack panel.
    pub fn rack_ui(&mut self, ui: &mut egui::Ui) {
        if self.mt.is_none() {
            ui.weak("Open or create a Multitrack session to use Track and Clip Effects.");
            return;
        }
        let playing = self.transport.is_playing();
        let selected_track = self.selected;
        let sel_clips = self.sel_clips.clone();
        let pre = self.mt.as_ref().map(MtSnapshot::capture);
        let edited = if let Some(mt) = self.mt.as_mut() { self.rack.show(ui, mt, selected_track, &sel_clips, playing) } else { false };
        if edited
            && let (Some(snap), Some(mt)) = (pre, &self.mt)
            && !snap.matches(mt)
        {
            if self.undo_gen != self.session_gen {
                self.undo.clear();
                self.redo.clear();
                self.undo_gen = self.session_gen;
            }
            self.undo.push(snap);
            self.redo.clear();
            self.sync_live_playback();
        }
        let actions = std::mem::take(&mut self.rack.actions);
        for act in actions {
            match act {
                MtRackAction::TogglePlay => self.toggle_play(),
                MtRackAction::ApplyClipRack => self.apply_clip_rack(),
                MtRackAction::EditClipSlot(slot) => {
                    self.request = Some(MtRequest::OpenClipRackSlot(slot));
                }
            }
        }
    }

    /// Draw any open floating Track Insert parameter editor window.
    pub fn rack_windows(&mut self, ctx: &egui::Context) {
        if let Some(mt) = self.mt.as_mut()
            && self.rack.insert_editor_ui(ctx, mt)
        {
            self.sync_live_playback();
        }
    }

    /// Build an `EffectDialog` for a slot in the Multitrack Clip Effects Rack.
    pub fn clip_rack_dialog_for(&self, slot: usize) -> Option<crate::effect_dialog::EffectDialog> {
        let s = self.rack.clip_rack.slots.get(slot)?;
        let index = wavcraft_core::effects::all().iter().position(|e| Some(e.id()) == s.effect.as_deref())?;
        let mut d = crate::effect_dialog::EffectDialog::new(index as u16, Some(s.params.clone()))?;
        d.mt_clip_rack_slot = Some(slot);
        Some(d)
    }

    /// Store edited parameters back into a Multitrack Clip Effects Rack slot.
    pub fn set_clip_rack_slot_params(&mut self, slot: usize, index: u16, values: Vec<f64>) {
        if let Some(e) = wavcraft_core::effects::all().get(usize::from(index))
            && self.rack.clip_rack.slots.get(slot).and_then(|s| s.effect.as_deref()) == Some(e.id())
        {
            self.rack.clip_rack.slots[slot].params = values;
        }
    }

    fn apply_clip_rack(&mut self) {
        let targets: Vec<ClipId> = self.sel_clips.clone();
        if targets.is_empty() {
            self.rack.note = "Select an audio clip first.".to_string();
            return;
        }
        let cfg = self.rack.clip_rack.clone();
        self.checkpoint();
        let mut applied = 0usize;
        let mut err_msg = None;
        if let Some(mt) = self.mt.as_mut() {
            for cid in targets {
                match mt.apply_rack_to_clip(cid, &cfg) {
                    Ok(src) => {
                        self.peak_cache.remove(&src);
                        applied += 1;
                    }
                    Err(e) => {
                        err_msg = Some(e.to_string());
                        break;
                    }
                }
            }
        }
        self.drop_checkpoint_if_unchanged();
        if let Some(err) = err_msg {
            self.rack.note = err.clone();
            self.message = Some(err);
        } else if applied > 0 {
            self.rack.clip_rack.bypass();
            self.rack.note = format!("Applied to {applied} clip(s)");
            self.message = None;
            self.sync_live_playback();
        }
    }
}
