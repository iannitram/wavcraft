//! Markers panel UI: header, scrollable table, row selection, and marker action bar.

mod actions;
mod table;

use wavcraft_core::actions::Editor;
use wavcraft_core::settings::{MarkerColumns, Settings};

use super::state::{MarkersUi, PanelOut};
use super::time_edit::Edge;

/// What a Start or End cell needs to know about its row and the input.
#[derive(Clone, Copy)]
struct CellCtx {
    /// The row is picked.
    picked: bool,
    /// The row is the only picked one (before this frame's click).
    only: bool,
    now: f64,
    delay: f64,
}

/// Pending inline edits collected while rendering the markers table.
#[derive(Default)]
struct TableEdits {
    /// The clicked row index, whether it was a double-click, and whether it was the Name cell.
    clicked: Option<(usize, bool, bool)>,
    commit_name: Option<(u64, String)>,
    commit_extent: Option<(u64, Edge, String)>,
}

/// A cell's click: None, or Some(double). A triple-click's third click is nothing.
fn hit(r: egui::Response) -> Option<bool> {
    if r.triple_clicked() {
        None
    } else if r.double_clicked() {
        Some(true)
    } else if r.clicked() {
        Some(false)
    } else {
        None
    }
}

impl MarkersUi {
    /// Draw the Markers panel table and action bar, applying edits and returning selection updates.
    pub fn panel(&mut self, ui: &mut egui::Ui, editor: &mut Editor, settings: &mut Settings) -> PanelOut {
        let mut out = PanelOut::default();
        ui.heading("Markers");
        let doc = editor.history.current();
        let (markers, rate) = (doc.markers().clone(), doc.sample_rate());
        ui.horizontal(|ui| {
            ui.label(format!("{} markers", markers.len()));
            ui.menu_button("Columns", |ui| {
                for (i, name) in MarkerColumns::NAMES.iter().enumerate() {
                    let mut on = settings.marker_columns.get(i);
                    if ui.checkbox(&mut on, *name).changed() {
                        settings.marker_columns.set(i, on);
                        out.columns_changed = true;
                    }
                }
            });
        });
        ui.separator();

        let (shift, ctrl) = ui.input(|i| (i.modifiers.shift, i.modifiers.command));
        let (now, delay) = (ui.input(|i| i.time), ui.ctx().options(|o| o.input_options.max_double_click_delay));
        let edits = self.draw_markers_table(ui, &markers, rate, settings.marker_columns, now, delay);
        let picked_ids: Vec<u64> = self.pick.indices(&markers).iter().filter_map(|&i| markers.id_at(i)).collect();
        ui.separator();

        let bar = self.draw_marker_actions(ui, &markers, &picked_ids);
        self.apply_marker_actions(editor, &markers, rate, &picked_ids, bar);

        if let Some((index, double, name)) = edits.clicked {
            out.select = self.row_click(&markers, index, shift, ctrl, double, name);
            self.rename_opened = (self.renaming.is_some() && self.focus_rename).then_some(now);
            self.typing_opened = (self.typing.is_some() && self.focus_typing).then_some(now);
        }
        // A typed edit ends when the pick is no longer that one marker alone.
        if self.typing.as_ref().is_some_and(|(id, _, _)| self.pick.ids != [*id]) {
            self.typing = None;
        }
        if let Some((id, name)) = edits.commit_name {
            editor.rename_marker(id, &name);
        }
        if let Some((id, edge, text)) = edits.commit_extent {
            super::time_edit::commit_typed_extent(editor, id, edge, &text);
        }
        out
    }
}
