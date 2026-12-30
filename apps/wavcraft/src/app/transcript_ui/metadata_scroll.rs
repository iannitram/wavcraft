//! Scrollable Metadata field editor list and pinned Apply row.

use crate::app::*;

impl WaveApp {
    /// Renders the scrollable Metadata field editors and the pinned Apply row.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn metadata_panel_scroll(
        &mut self,
        ui: &mut egui::Ui,
        src: &Arc<wavcraft_core::doc::SourceFormat>,
        keys: &[String],
        visible: &[bool],
        rows: &[wavcraft_core::meta_view::Row],
        needle: &str,
        fields_height: f32,
        changed: bool,
    ) -> bool {
        egui::ScrollArea::vertical().max_height(fields_height).show(ui, |ui| {
            let mut heading = String::new();
            for ((field, text), show) in keys.iter().zip(self.meta_draft.iter_mut()).zip(visible.iter()) {
                if !*show {
                    continue;
                }
                let group = meta_labels::group(field);
                if group != heading {
                    ui.strong(&group);
                    heading = group;
                }
                ui.label(meta_labels::label(rows, field));
                if *field == "coding_history" {
                    crate::dialog::keeps_enter(&ui.add(egui::TextEdit::multiline(text).desired_rows(3).desired_width(f32::INFINITY)));
                } else {
                    ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY));
                }
            }
            if let Some(why) = &src.meta.xmp_problem {
                ui.add_space(theme::metrics().space_s);
                ui.colored_label(
                    theme::pal().alert,
                    format!("The XMP packet could not be read ({why}). It is kept as it is and cannot be edited here."),
                );
            } else if let Some(x) = &src.meta.xmp {
                let unknown = x.properties().iter().filter(|p| !p.known).count();
                if unknown > 0 {
                    ui.add_space(theme::metrics().space_s);
                    ui.label(format!("{unknown} other XMP properties are kept as they are."));
                }
            }
            if !needle.is_empty() {
                let others: Vec<_> = wavcraft_core::meta_view::filter_rows(wavcraft_core::meta_view::rows(&src.meta), needle)
                    .into_iter()
                    .filter(|r| r.key.starts_with("xmp:"))
                    .collect();
                for r in others {
                    ui.label(format!("{} = {}", r.label, r.value));
                }
            }
        });
        ui.separator();
        let mut apply = false;
        ui.horizontal(|ui| {
            apply = ui.add_enabled(changed, egui::Button::new("Apply")).clicked();
            if changed {
                ui.weak(tr("metadata.not_applied"));
            }
        });
        apply
    }
}
