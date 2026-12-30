//! Status bar document fields, output device, transport, and pointer readout.

use crate::app::*;

impl WaveApp {
    /// Renders document fields, transport state, pointer readout, and warnings in the status bar.
    pub(in crate::app) fn frame_status_doc(
        &mut self,
        ui: &mut egui::Ui,
        free: Option<Option<u64>>,
        fields: wavcraft_core::statusbar::StatusFields,
        convert: &mut bool,
    ) {
        if let Some(doc) = &self.doc {
            let rate = doc.sample_rate();
            let mut first = true;
            let mut gap = |ui: &mut egui::Ui| {
                if !first {
                    ui.separator();
                }
                first = false;
            };
            for field in StatusField::ALL {
                if !fields.is_shown(field) {
                    continue;
                }
                let text = match field {
                    StatusField::Name => doc.name().to_string(),
                    StatusField::Format => format!("{:?}", doc.info.format),
                    StatusField::SampleRate => format!("{rate} Hz"),
                    StatusField::BitDepth => statusbar::sample_label(doc.info.sample_format).to_string(),
                    StatusField::Channels => format!("{} ch", doc.channels()),
                    StatusField::FileSize => format!(
                        "{} uncompressed",
                        wavcraft_core::space::format_bytes(statusbar::uncompressed_bytes(
                            doc.frames() as u64,
                            doc.channels() as u64,
                            doc.info.sample_format
                        ))
                    ),
                    StatusField::Duration => self.fmt_time(doc.frames()),
                    StatusField::FreeSpace => match free.flatten() {
                        Some(bytes) => format!("{} free", wavcraft_core::space::format_bytes(bytes)),
                        None => "free space unknown".to_string(),
                    },
                    StatusField::Selection if self.selection.is_empty() => tr_args("status.cursor", &[&self.fmt_time(self.selection.start())]),
                    StatusField::Selection => {
                        format!("Selection {} – {}", self.fmt_time(self.selection.start()), self.fmt_time(self.selection.end()))
                    }
                    StatusField::SelectionLength if self.selection.is_empty() => continue,
                    StatusField::SelectionLength => format!("Length {}", self.fmt_time(self.selection.end() - self.selection.start())),
                    StatusField::Output => {
                        gap(ui);
                        match &self.player.error {
                            Some(e) => ui.colored_label(theme::pal().cursor, tr_args("status.no_sound", &[e])),
                            None if self.player.failed() => ui.colored_label(theme::pal().cursor, tr("status.no_sound_stopped")),
                            None => {
                                let i = self.player.info();
                                if i.resampling {
                                    ui.label(format!("Out: {} ({} -> {} Hz, {})", self.player.device, i.doc_rate, i.device_rate, i.quality.as_str()))
                                } else {
                                    ui.label(tr_args("status.out", &[&self.player.device]))
                                }
                            }
                        };
                        continue;
                    }
                };
                gap(ui);
                if matches!(field, StatusField::Format | StatusField::BitDepth) {
                    // The sample type (f76): double-click opens Convert Sample Type.
                    let r = ui.add(egui::Label::new(text).sense(Sense::click())).on_hover_text("Double-click to convert the sample type");
                    *convert |= r.double_clicked();
                } else {
                    ui.label(text);
                }
            }
            // What was wrong with the file that still opened: the first in the bar, all of
            // them on hover. Always shown, whichever fields are.
            // The transport and the last operation (A327), then what is under the pointer (A079).
            let transport = match self.transport.mode {
                Mode::Playing => "Playing",
                Mode::Paused => "Paused",
                Mode::Stopped => "Stopped",
            };
            gap(ui);
            ui.label(transport);
            if let Some((what, took)) = &self.last_op {
                gap(ui);
                ui.label(format!("· {what}: {}", readout::duration_text(took.as_millis() as u64))).on_hover_text("How long the last operation took");
            }
            if let Some(r) = &self.pointer {
                gap(ui);
                let sample = r.channel().and_then(|c| self.sample_at(c, r.frame));
                ui.label(r.text(rate, sample));
            }
            if let Some(first_warning) = doc.warnings().first() {
                gap(ui);
                ui.colored_label(theme::pal().cursor, format!("Warning: {first_warning}")).on_hover_text(doc.warnings().join("\n"));
            }
        } else if self.editor.is_some() {
            ui.label(format!("{} (no audio yet): paste into it, or File › Save As once it has some", path_name(&self.doc_path)));
        } else {
            ui.label(tr("status.hint"));
        }
    }
}
