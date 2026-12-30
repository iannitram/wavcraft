//! Raw Data import dialog and Mix Paste execution and dialog.

use crate::app::*;

impl WaveApp {
    /// File › Import › Raw Data…: rate, channels, sample format, byte order and start offset.
    pub(in crate::app) fn raw_import_dialog(&mut self, ctx: &egui::Context) {
        let Some(d) = self.raw_import.as_mut() else { return };
        let mut choice = None;
        let cancelled = Dialog::new("Import Raw Data").cancelable(ctx, |ui| {
            ui.label(d.path.display().to_string());
            egui::Grid::new("raw_import").num_columns(2).show(ui, |ui| {
                ui.label("Sample rate (Hz):");
                ui.text_edit_singleline(&mut d.rate);
                ui.end_row();
                ui.label("Channels (1-32):");
                ui.text_edit_singleline(&mut d.channels);
                ui.end_row();
                ui.label("Sample format:");
                egui::ComboBox::from_id_salt("raw_enc").selected_text(RAW_CHOICES[d.encoding].0).show_ui(ui, |ui| {
                    for (i, (name, _)) in RAW_CHOICES.iter().enumerate() {
                        ui.selectable_value(&mut d.encoding, i, *name);
                    }
                });
                ui.end_row();
                ui.label("Byte order:");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut d.big_endian, false, "Little-endian");
                    ui.radio_value(&mut d.big_endian, true, "Big-endian");
                });
                ui.end_row();
                ui.label("Start offset (bytes):");
                ui.text_edit_singleline(&mut d.offset);
                ui.end_row();
            });
            choice = Buttons::ok_cancel().answer(ui).or(choice);
        });
        if cancelled {
            choice = Some(false);
        }
        match choice {
            Some(true) => match d.spec() {
                Ok(spec) => {
                    let path = d.path.clone();
                    self.raw_import = None;
                    self.open_as(path, Some(spec), ctx);
                }
                Err(e) => self.error = Some(format!("Import Raw Data: {e}")),
            },
            Some(false) => self.raw_import = None,
            None => {}
        }
    }

    /// Edit › Mix Paste: paste the clipboard (or a file) at the cursor with the request's mode.
    /// One History step, "Mix Paste".
    pub(in crate::app) fn run_mix_paste(&mut self, req: mixpaste::Request, ctx: &egui::Context) -> Result<(), String> {
        let at = self.selection.start() as u64;
        let source = match &req.file {
            Some(path) => Some(mixpaste::clip_from_file(path, &self.sessions.path)?),
            None => None,
        };
        let editor = self.editor.as_mut().ok_or("Mix Paste: no file is open")?;
        let out = editor.mix_paste(at, source, &req.opts, &AtomicBool::new(false)).map_err(|e| format!("Mix Paste: {e}"))?;
        self.selection = Selection { anchor: out.selection.start as usize, head: out.selection.end as usize };
        self.notice = out.message;
        self.error = None;
        if out.doc_changed {
            self.rebuild(ctx);
        }
        Ok(())
    }

    /// Show the Mix Paste dialog and execute the request on confirmation.
    pub(in crate::app) fn mix_paste_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.mix_paste.as_mut() else { return };
        let mut choice = None;
        let cancelled = Dialog::new("Mix Paste").cancelable(ctx, |ui| {
            choice = dialog.ui(ui);
        });
        if cancelled {
            choice = Some(false);
        }
        match choice {
            Some(true) => match dialog.request() {
                Ok(req) => {
                    self.mix_paste = None;
                    if let Err(why) = self.run_mix_paste(req, ctx) {
                        self.error = Some(why);
                    }
                }
                Err(why) => self.error = Some(format!("Mix Paste: {why}")),
            },
            Some(false) => self.mix_paste = None,
            None => {}
        }
    }
}
