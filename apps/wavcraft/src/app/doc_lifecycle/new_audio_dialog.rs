//! New Audio File dialog, document action dispatch, closing, and doc info.

use crate::app::*;

impl WaveApp {
    /// The File › New › Audio File dialog: sample rate, channels, bit depth.
    pub(in crate::app) fn new_audio_dialog(&mut self, ctx: &egui::Context) {
        let Some(d) = self.new_audio.as_mut() else { return };
        let mut choice = None;
        let cancelled = Dialog::new("New Audio File").cancelable(ctx, |ui| {
            egui::Grid::new("new_audio").num_columns(2).show(ui, |ui| {
                ui.label("Sample rate:");
                egui::ComboBox::from_id_salt("rate").selected_text(format!("{} Hz", d.rate)).show_ui(ui, |ui| {
                    for r in [8_000, 11_025, 16_000, 22_050, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000] {
                        ui.selectable_value(&mut d.rate, r, format!("{r} Hz"));
                    }
                });
                ui.end_row();
                ui.label("Channels:");
                egui::ComboBox::from_id_salt("channels")
                    .selected_text(match d.channels {
                        1 => "Mono".to_string(),
                        2 => "Stereo".to_string(),
                        6 => "5.1".to_string(),
                        n => format!("{n} channels"),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.channels, 1, "Mono");
                        ui.selectable_value(&mut d.channels, 2, "Stereo");
                        ui.selectable_value(&mut d.channels, 6, "5.1");
                    });
                ui.end_row();
                ui.label("Bit depth:");
                egui::ComboBox::from_id_salt("bits")
                    .selected_text(if d.bits == 32 { "32-bit float".to_string() } else { format!("{}-bit", d.bits) })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.bits, 16, "16-bit");
                        ui.selectable_value(&mut d.bits, 24, "24-bit");
                        ui.selectable_value(&mut d.bits, 32, "32-bit float");
                    });
                ui.end_row();
            });
            choice = Buttons::ok_cancel().answer(ui).or(choice);
        });
        if cancelled {
            choice = Some(false);
        }
        match choice {
            Some(true) => {
                if let Some(d) = self.new_audio.take()
                    && let Err(e) = self.new_audio_file(d.rate, d.channels, d.bits, ctx)
                {
                    self.error = Some(e);
                }
            }
            Some(false) => self.new_audio = None,
            None => {}
        }
    }

    /// The actions that add, close or save documents: the window carries them out.
    /// `interactive` is false for the control channel, which cannot answer a dialog.
    pub(in crate::app) fn run_doc_action(&mut self, id: ActionId, ctx: &egui::Context, interactive: bool) -> Result<bool, String> {
        match id {
            ActionId::CopyToNew => self.copy_to_new(ctx)?,
            ActionId::PasteToNew => self.paste_to_new(ctx)?,
            ActionId::CloseAll => self.close_all_docs(interactive)?,
            ActionId::SaveAll => self.save_all_docs(interactive)?,
            _ => return Err(format!("{} is not available now", actions::action(id).menu)),
        }
        Ok(false)
    }

    /// File › Close: close the current document, asking first when it has unsaved changes.
    pub(in crate::app) fn close_doc(&mut self) -> Result<(), String> {
        if self.editor.is_none() {
            return Err("no file is open".to_string());
        }
        if let Some(why) = self.close_blocked() {
            return Err(why);
        }
        if self.unsaved() {
            self.closing_doc = true;
            self.confirm_close = true;
        } else {
            self.remove_current();
        }
        Ok(())
    }

    /// Name, unsaved mark and length of open document `i`.
    pub(in crate::app) fn doc_info(&self, i: usize) -> (String, bool, u64) {
        let frames = |e: &Option<Editor>| e.as_ref().map_or(0, |e| e.history.current().len_frames());
        match self.docs.locate(i) {
            Where::Current => (path_name(&self.doc_path), self.unsaved(), frames(&self.editor)),
            Where::Parked(p) => self
                .docs
                .parked()
                .get(p)
                .map_or_else(|| (String::new(), false, 0), |s| (path_name(&s.doc_path), is_unsaved(&s.editor, &s.saved), frames(&s.editor))),
        }
    }
}
