use egui::vec2;
use wavcraft_core::convert::{PresetFile, Quality};
use wavcraft_core::dither::Shaping;

use super::state::{Bits, Chans, ConvertDialog, DITHER_TYPES, Outcome, RATES};

impl ConvertDialog {
    pub fn show(&mut self, ctx: &egui::Context, presets: &mut PresetFile) -> Outcome {
        let mut out = Outcome::Open;
        egui::Window::new("Convert Sample Type").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(
            ctx,
            |ui| {
                ui.horizontal(|ui| {
                    ui.label("Preset:");
                    let mut picked = None;
                    egui::ComboBox::from_id_salt("convert-preset").selected_text("Choose…").show_ui(ui, |ui| {
                        for p in presets.all() {
                            if ui.selectable_label(false, &p.name).clicked() {
                                picked = Some(p);
                            }
                        }
                    });
                    if let Some(p) = picked {
                        self.load(&p.settings);
                        self.preset_name = p.name;
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Sample rate (Hz):");
                    ui.add(egui::TextEdit::singleline(&mut self.rate).desired_width(crate::theme::metrics().text_field_small_width));
                    egui::ComboBox::from_id_salt("convert-rate").selected_text("Common").show_ui(ui, |ui| {
                        for r in RATES {
                            if ui.selectable_label(self.rate == r.to_string(), format!("{r}")).clicked() {
                                self.rate = r.to_string();
                            }
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Resample quality:");
                    egui::ComboBox::from_id_salt("convert-quality").selected_text(self.quality.name()).show_ui(ui, |ui| {
                        for q in Quality::ALL {
                            ui.selectable_value(&mut self.quality, q, q.name());
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Channels:");
                    ui.selectable_value(&mut self.chans, Chans::Keep, format!("Keep ({})", self.src_channels));
                    ui.selectable_value(&mut self.chans, Chans::Mono, "Mono");
                    ui.add_enabled_ui(self.src_channels == 1, |ui| ui.selectable_value(&mut self.chans, Chans::Stereo, "Stereo (copy)"));
                });
                if self.chans == Chans::Mono && self.src_channels > 1 {
                    for (i, pct) in self.mix.iter_mut().enumerate() {
                        let name = match (self.src_channels, i) {
                            (2, 0) => "Left".to_string(),
                            (2, _) => "Right".to_string(),
                            _ => format!("Channel {}", i + 1),
                        };
                        ui.horizontal(|ui| {
                            ui.label(format!("  {name} into the mix (%):"));
                            ui.add(egui::DragValue::new(pct).range(0.0..=200.0).speed(1.0));
                        });
                    }
                }
                ui.horizontal(|ui| {
                    ui.label("Bit depth:");
                    ui.selectable_value(&mut self.bits, Bits::Keep, "Keep");
                    ui.selectable_value(&mut self.bits, Bits::B16, "16-bit");
                    ui.selectable_value(&mut self.bits, Bits::B24, "24-bit");
                    ui.selectable_value(&mut self.bits, Bits::F32, "32-bit float");
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.dithering, "Dithering");
                    ui.add_enabled_ui(self.dithering, |ui| {
                        ui.label("Dither Type:");
                        egui::ComboBox::from_id_salt("convert-dither-type").selected_text(self.dither_type.name()).show_ui(ui, |ui| {
                            for d in DITHER_TYPES {
                                ui.selectable_value(&mut self.dither_type, d, d.name());
                            }
                        });
                    });
                    ui.label("Noise shaping:");
                    egui::ComboBox::from_id_salt("convert-shaping").selected_text(self.shaping.name()).show_ui(ui, |ui| {
                        for sh in Shaping::ALL {
                            ui.selectable_value(&mut self.shaping, sh, sh.name());
                        }
                    });
                });
                ui.label("The depth and dither are used when the file is saved to 16 or 24 bits. Dither is off unless you choose it.");
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Preset name:");
                    ui.add(egui::TextEdit::singleline(&mut self.preset_name).desired_width(crate::theme::metrics().text_field_preset_width));
                    if ui.button("Save preset").clicked() {
                        self.message = Some(match self.settings().and_then(|s| presets.save(&self.preset_name, s)) {
                            Ok(()) => format!("Saved preset {:?}", self.preset_name.trim()),
                            Err(e) => e,
                        });
                    }
                    let is_user = presets.user().iter().any(|p| p.name.eq_ignore_ascii_case(self.preset_name.trim()));
                    if ui.add_enabled(is_user, egui::Button::new("Delete preset")).clicked() {
                        self.message = Some(match presets.delete(&self.preset_name) {
                            Ok(()) => format!("Deleted preset {:?}", self.preset_name.trim()),
                            Err(e) => e,
                        });
                    }
                });
                if let Some(m) = &self.message {
                    ui.label(m);
                }
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        match self.settings() {
                            Ok(s) => out = Outcome::Apply(s),
                            Err(e) => self.message = Some(e),
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        out = Outcome::Cancel;
                    }
                });
            },
        );
        out
    }
}
