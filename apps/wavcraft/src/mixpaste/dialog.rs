//! The Edit › Mix Paste dialog state, validation, and UI.

use std::path::PathBuf;
use std::time::Duration;

use wavcraft_core::doc::edit::{MixMode, MixOptions};

use super::Request;

/// The dialog's fields while it is up.
#[derive(Debug, Clone)]
pub struct Dialog {
    pub mode: MixMode,
    pub copied: [String; 2],
    pub existing: [String; 2],
    pub invert: bool,
    pub fade_ms: String,
    pub loops: String,
    pub from_file: bool,
    pub file: String,
}

impl Dialog {
    pub fn new() -> Dialog {
        Dialog {
            mode: MixMode::Overlap,
            copied: ["100".into(), "100".into()],
            existing: ["100".into(), "100".into()],
            invert: false,
            fade_ms: "0".into(),
            loops: "1".into(),
            from_file: false,
            file: String::new(),
        }
    }

    /// The request the fields describe, or what is wrong with them.
    pub fn request(&self) -> Result<Request, String> {
        let pct = |f: &[String; 2]| -> Result<Vec<f64>, String> {
            f.iter()
                .map(|s| s.trim().parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0).ok_or_else(|| format!("bad percent {s:?}")))
                .collect()
        };
        let mut opts = MixOptions::new(self.mode);
        opts.copied_pct = pct(&self.copied)?;
        opts.existing_pct = pct(&self.existing)?;
        opts.invert = self.invert;
        opts.crossfade =
            Duration::from_secs_f64(self.fade_ms.trim().parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0).ok_or("bad crossfade")? / 1000.0);
        opts.loops = self.loops.trim().parse::<u32>().ok().filter(|n| *n >= 1).ok_or("Loop Paste must be 1 or more")?;
        let file = if self.from_file {
            let f = self.file.trim();
            if f.is_empty() {
                return Err("type the path of the file to paste".to_string());
            }
            Some(PathBuf::from(f))
        } else {
            None
        };
        Ok(Request { opts, file })
    }

    /// Draw the fields; `Some(true)` is OK, `Some(false)` Cancel.
    pub fn ui(&mut self, ui: &mut egui::Ui) -> Option<bool> {
        let mut choice = None;
        egui::ComboBox::from_label("Paste type")
            .selected_text(match self.mode {
                MixMode::Insert => "Insert",
                MixMode::Overlap => "Overlap (mix)",
                MixMode::Overwrite => "Overwrite",
                MixMode::Modulate => "Modulate",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.mode, MixMode::Insert, "Insert");
                ui.selectable_value(&mut self.mode, MixMode::Overlap, "Overlap (mix)");
                ui.selectable_value(&mut self.mode, MixMode::Overwrite, "Overwrite");
                ui.selectable_value(&mut self.mode, MixMode::Modulate, "Modulate");
            });
        let m = crate::theme::metrics();
        for (label, f) in
            [("Copied audio volume (%), left / right", &mut self.copied), ("Existing audio volume (%), left / right", &mut self.existing)]
        {
            ui.horizontal(|ui| {
                ui.label(label);
                ui.add(egui::TextEdit::singleline(&mut f[0]).desired_width(m.text_field_short_width));
                ui.add(egui::TextEdit::singleline(&mut f[1]).desired_width(m.text_field_short_width));
            });
        }
        ui.checkbox(&mut self.invert, "Invert the pasted audio");
        ui.horizontal(|ui| {
            ui.label("Crossfade at the edges (ms)");
            ui.add(egui::TextEdit::singleline(&mut self.fade_ms).desired_width(m.text_field_short_width));
            ui.label("Loop Paste count");
            ui.add(egui::TextEdit::singleline(&mut self.loops).desired_width(m.text_field_tiny_width));
        });
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.from_file, false, "Clipboard");
            ui.radio_value(&mut self.from_file, true, "File");
            ui.add_enabled(self.from_file, egui::TextEdit::singleline(&mut self.file).hint_text("path of an audio file"));
        });
        ui.horizontal(|ui| {
            if ui.button("OK").clicked() {
                choice = Some(true);
            }
            if ui.button("Cancel").clicked() {
                choice = Some(false);
            }
        });
        choice
    }
}
