//! egui window rendering for the Batch Process panel.

use wavcraft_core::batch::{Op, Outcome};
use wavcraft_core::save::SampleType;

use super::state::{AUDIO_EXTENSIONS, BatchPanel};

impl BatchPanel {
    /// The panel window.
    pub fn ui(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let mut open = true;
        let idle = !self.running();
        let m = crate::theme::metrics();
        egui::Window::new("Batch Process").open(&mut open).default_width(m.batch_dialog_width).show(ctx, |ui| {
            ui.add_enabled_ui(idle, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("Files");
                    if ui.button("Add Files…").clicked()
                        && let Some(files) = rfd::FileDialog::new().add_filter("Audio", AUDIO_EXTENSIONS).pick_files()
                    {
                        for f in files {
                            let _ = self.add_path(&f);
                        }
                    }
                    if ui.button("Add Folder…").clicked()
                        && let Some(dir) = rfd::FileDialog::new().pick_folder()
                    {
                        match self.add_path(&dir) {
                            Ok(0) => self.message = Some("No audio files in that folder.".to_string()),
                            Ok(_) => {}
                            Err(e) => self.message = Some(e),
                        }
                    }
                    if ui.button("Clear").clicked() {
                        self.job.inputs.clear();
                        self.results.clear();
                    }
                });
            });
            egui::ScrollArea::vertical().id_salt("batch files").max_height(160.0).show(ui, |ui| {
                let mut remove = None;
                for (i, f) in self.job.inputs.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if idle && ui.small_button("✕").clicked() {
                            remove = Some(i);
                        }
                        let name = f.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                        let status = match self.results.get(i).cloned().flatten() {
                            Some(Outcome::Ok { .. }) => "  ok".to_string(),
                            Some(Outcome::Failed { reason }) => format!("  failed: {reason}"),
                            Some(Outcome::Cancelled) => "  cancelled".to_string(),
                            None if self.current == Some(i) => format!("  {:.0}%", self.file_progress * 100.0),
                            None => String::new(),
                        };
                        ui.label(format!("{name}{status}")).on_hover_text(f.display().to_string());
                    });
                }
                if let Some(i) = remove {
                    self.job.inputs.remove(i);
                    self.results.clear();
                }
            });
            ui.separator();
            ui.add_enabled_ui(idle, |ui| {
                ui.strong("Steps (in order)");
                let mut remove = None;
                for (i, op) in self.job.ops.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.small_button("✕").clicked() {
                            remove = Some(i);
                        }
                        ui.label(op.describe());
                    });
                }
                if let Some(i) = remove {
                    self.job.ops.remove(i);
                }
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.peak_text).desired_width(m.text_field_compact_width));
                    if ui.button("Add Normalize to peak (dBFS)").clicked()
                        && let Ok(Op::NormalizePeak { target_db }) = Op::parse(&format!("normalize peak={}", self.peak_text.trim()))
                    {
                        self.job.ops.push(Op::NormalizePeak { target_db });
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.gain_text).desired_width(m.text_field_compact_width));
                    if ui.button("Add Gain (dB)").clicked()
                        && let Ok(op) = Op::parse(&format!("gain db={}", self.gain_text.trim()))
                    {
                        self.job.ops.push(op);
                    }
                    if ui.button("Add Mix to Mono").clicked() {
                        self.job.ops.push(Op::ToMono);
                    }
                });
                ui.separator();
                ui.strong("Save as WAV");
                ui.horizontal(|ui| {
                    ui.label("Folder");
                    ui.label(self.job.out_dir.display().to_string());
                    if ui.button("Choose…").clicked()
                        && let Some(dir) = rfd::FileDialog::new().pick_folder()
                    {
                        self.job.out_dir = dir;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Name").on_hover_text("{name} is the input's name, {n} its place in the list");
                    ui.add(egui::TextEdit::singleline(&mut self.job.pattern).desired_width(m.text_field_pattern_width));
                    ui.label(".wav");
                });
                ui.horizontal(|ui| {
                    ui.label("Sample type");
                    let types = [
                        (None, "Same as source"),
                        (Some(SampleType::Int16), "16-bit"),
                        (Some(SampleType::Int24), "24-bit"),
                        (Some(SampleType::Float32), "32-bit float"),
                    ];
                    let label = types.iter().find(|(t, _)| *t == self.job.sample_type).map_or("", |(_, l)| *l);
                    egui::ComboBox::from_id_salt("batch type").selected_text(label).show_ui(ui, |ui| {
                        for (t, l) in types {
                            ui.selectable_value(&mut self.job.sample_type, t, l);
                        }
                    });
                });
                ui.checkbox(&mut self.job.overwrite, "Replace existing files (including the originals)")
                    .on_hover_text("Off: a file that already exists in the output folder is skipped and reported as failed.");
            });
            ui.separator();
            ui.horizontal(|ui| {
                if idle {
                    if ui.add_enabled(!self.job.inputs.is_empty(), egui::Button::new("Run")).clicked() {
                        let root = wavcraft_core::store::default_sessions_root();
                        if let Err(e) = self.start(&root, ui.ctx()) {
                            self.message = Some(e);
                        }
                    }
                } else if ui.button("Cancel").clicked() {
                    self.cancel();
                }
                if let Some(m) = &self.message {
                    ui.label(m);
                }
            });
            if !idle || self.overall > 0.0 {
                ui.add(egui::ProgressBar::new(self.overall as f32).text(format!("Overall {:.0}%", self.overall * 100.0)));
            }
        });
        self.open = open;
    }
}
