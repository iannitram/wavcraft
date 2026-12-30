//! Format, sample-type, dither, AIFF, MP3, and preset action controls for the export dialog.

use crate::app::*;

impl WaveApp {
    /// Draw the format, sample-type, dither, AIFF, and MP3 controls inside the export dialog.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn export_format_controls(
        ui: &mut egui::Ui,
        choice: &mut ExportChoice,
        dithering: &mut bool,
        dither_type: &mut DitherType,
        shaping: &mut Shaping,
        mp3_bitrate: &mut u32,
        mp3_mono: &mut bool,
        mono_file: bool,
    ) {
        ui.horizontal(|ui| {
            ui.label("Format:");
            for f in [SaveFormat::Wav, SaveFormat::Aiff, SaveFormat::Flac, SaveFormat::Mp3] {
                ui.radio_value(&mut choice.format, f, f.name());
            }
        });
        ui.horizontal(|ui| {
            ui.label("Sample type:");
            for ty in [SampleType::Int16, SampleType::Int24, SampleType::Int32, SampleType::Float32] {
                ui.add_enabled_ui(choice.format != SaveFormat::Mp3 && choice.format.accepts(ty), |ui| {
                    ui.radio_value(&mut choice.ty, ty, ty.describe())
                });
            }
        });
        ui.add_enabled_ui(choice.format != SaveFormat::Mp3 && matches!(choice.ty, SampleType::Int16 | SampleType::Int24 | SampleType::Int32), |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(dithering, "Dithering");
                ui.add_enabled_ui(*dithering, |ui| {
                    ui.label("Dither Type:");
                    egui::ComboBox::from_id_salt("export-dither-type").selected_text(dither_type.name()).show_ui(ui, |ui| {
                        for d in [DitherType::Triangular, DitherType::Rectangular] {
                            ui.selectable_value(dither_type, d, d.name());
                        }
                    });
                });
                ui.label("Noise shaping:");
                egui::ComboBox::from_id_salt("export-shaping").selected_text(shaping.name()).show_ui(ui, |ui| {
                    for sh in Shaping::ALL {
                        ui.selectable_value(shaping, sh, sh.name());
                    }
                });
            });
        });
        ui.weak("Used when the saved depth is lower than the file's depth. Dither is off unless you choose it.");
        if choice.format == SaveFormat::Aiff {
            ui.horizontal(|ui| {
                ui.label("AIFF:");
                for k in AiffKind::ALL {
                    ui.radio_value(&mut choice.aiff, k, k.describe());
                }
            });
            if choice.ty == SampleType::Float32 {
                ui.weak("32-bit float is always AIFF-C fl32, big-endian.");
            }
        }
        if choice.format == SaveFormat::Mp3 {
            ui.horizontal(|ui| {
                ui.label("Bit rate:");
                egui::ComboBox::from_id_salt("export-mp3-bitrate").selected_text(format!("{mp3_bitrate} kbps")).show_ui(ui, |ui| {
                    for b in MP3_BITRATES {
                        ui.selectable_value(mp3_bitrate, b, format!("{b} kbps"));
                    }
                });
                ui.add_enabled(!mono_file, egui::Checkbox::new(mp3_mono, "Mono"));
            });
        }
    }

    /// Apply load, save, and delete preset actions from the export dialog.
    pub(in crate::app) fn apply_export_preset_actions(&mut self, load: Option<String>, save_preset: bool, delete: Option<String>) {
        if let Some(name) = load
            && let Some(c) = self.export_presets.get(&name)
        {
            self.export_choice = c;
            self.export_preset_name = name;
        }
        if save_preset {
            let r = self.export_presets.set(&self.export_preset_name, self.export_choice).and_then(|()| self.store_presets());
            match r {
                Ok(()) => self.notice = Some(format!("Saved the export preset {}", self.export_preset_name.trim())),
                Err(e) => self.error = Some(e),
            }
        }
        if let Some(name) = delete {
            if self.export_presets.remove(&name) {
                match self.store_presets() {
                    Ok(()) => self.notice = Some(format!("Deleted the export preset {}", name.trim())),
                    Err(e) => self.error = Some(e),
                }
            } else {
                self.error = Some(format!("No export preset named {}", name.trim()));
            }
        }
    }
}
