//! Marker panel bottom action bar: Delete, Merge, range conversions, colour swatches, and description.

use wavcraft_core::Markers;
use wavcraft_core::actions::Editor;
use wavcraft_core::i18n::{tr, tr_args};

use crate::markers_panel::state::{MarkersUi, buttons_for, point_range};
use crate::theme;

/// Actions triggered from the picked-markers toolbar and description field in one frame.
#[derive(Default)]
pub(super) struct MarkerBarActions {
    pub(super) add: bool,
    merge: bool,
    delete: bool,
    to_range: bool,
    to_point: bool,
    set_color: Option<(u64, u8)>,
    set_desc: Option<(u64, String)>,
}

impl MarkersUi {
    /// Draw Add, Delete, Merge, conversion buttons, colour swatches, and single-marker description editor.
    pub(super) fn draw_marker_actions(&mut self, ui: &mut egui::Ui, markers: &Markers, picked_ids: &[u64]) -> MarkerBarActions {
        let mut bar = MarkerBarActions::default();
        let enabled = buttons_for(markers, &self.pick);
        ui.horizontal_wrapped(|ui| {
            let mut add = ui.button(tr("markers.add"));
            if !self.add_keys.is_empty() {
                add = add.on_hover_text(tr_args("markers.add_tip", &[&self.add_keys]));
            }
            bar.add = add.clicked();
            bar.delete = ui.add_enabled(enabled.delete, egui::Button::new("Delete")).clicked();
            bar.merge = ui.add_enabled(enabled.merge, egui::Button::new("Merge")).on_hover_text("Make the picked markers one range").clicked();
            bar.to_range = ui.add_enabled(enabled.to_range, egui::Button::new("To Range")).clicked();
            bar.to_point = ui.add_enabled(enabled.to_point, egui::Button::new("To Point")).clicked();
        });
        if let [id] = picked_ids {
            // The colour choice has a row of its own, which wraps in a narrow dock.
            ui.horizontal_wrapped(|ui| {
                let current = markers.iter().find(|m| m.id == *id).map_or(0, |m| m.color);
                if ui.selectable_label(current == 0, "No color").clicked() {
                    bar.set_color = Some((*id, 0u8));
                }
                for (n, (name, c)) in wavcraft_core::PALETTE.iter().enumerate() {
                    let n = (n + 1) as u8;
                    let swatch = egui::RichText::new(if current == n { "\u{25cf}" } else { "\u{25cb}" }).color(theme::rgb(c[0], c[1], c[2]));
                    if ui.button(swatch).on_hover_text(*name).clicked() {
                        bar.set_color = Some((*id, n));
                    }
                }
            });
            let stored = markers.iter().find(|m| m.id == *id).map(|m| m.description.clone()).unwrap_or_default();
            if self.desc_edit.as_ref().is_none_or(|(i, _)| *i != *id) {
                self.desc_edit = Some((*id, stored.clone()));
            }
            if let Some((_, text)) = self.desc_edit.as_mut() {
                ui.label("Description");
                let edit = ui.add(egui::TextEdit::multiline(text).desired_rows(2).desired_width(f32::INFINITY));
                crate::dialog::keeps_enter(&edit);
                if edit.lost_focus() && *text != stored {
                    bar.set_desc = Some((*id, text.clone()));
                }
            }
        } else {
            self.desc_edit = None;
        }
        bar
    }

    /// Apply any marker toolbar or description edits to the editor and keep local UI state consistent.
    pub(super) fn apply_marker_actions(&mut self, editor: &mut Editor, markers: &Markers, rate: u32, picked_ids: &[u64], bar: MarkerBarActions) {
        if bar.delete {
            editor.delete_markers(picked_ids);
            self.pick.ids.clear();
            self.renaming = None;
            self.typing = None;
            self.desc_edit = None;
        }
        if bar.merge {
            editor.merge_markers(picked_ids);
            self.pick.ids.retain(|i| editor.history.current().markers().index_of(*i).is_some());
        }
        if let [id] = picked_ids {
            if bar.to_range {
                let start = markers.iter().find(|m| m.id == *id).map_or(0, |m| m.start);
                let len = editor.history.current().len_frames();
                editor.set_marker_extent(*id, point_range(start, rate, len));
            } else if bar.to_point
                && let Some(m) = markers.iter().find(|m| m.id == *id)
            {
                editor.set_marker_extent(*id, m.start..m.start);
            }
        }
        if let Some((id, n)) = bar.set_color {
            editor.set_marker_color(id, n);
        }
        if let Some((id, text)) = bar.set_desc {
            editor.set_marker_description(id, &text);
            self.desc_edit = None;
        }
    }
}
