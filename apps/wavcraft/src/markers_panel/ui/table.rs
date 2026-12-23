//! Scrollable markers table and inline name / time-cell editing.

use egui::Key;
use wavcraft_core::settings::MarkerColumns;
use wavcraft_core::{Marker, Markers, format_time};

use crate::markers_panel::state::MarkersUi;
use crate::markers_panel::time_edit::Edge;
use crate::theme;

use super::{CellCtx, TableEdits, hit};

impl MarkersUi {
    /// Render the scrollable markers grid and collect any row click or inline edit commits.
    pub(super) fn draw_markers_table(
        &mut self,
        ui: &mut egui::Ui,
        markers: &Markers,
        rate: u32,
        cols: MarkerColumns,
        (now, delay): (f64, f64),
        max_height: f32,
    ) -> TableEdits {
        let time = |frame: u64| format_time(frame as usize, rate);
        let mut edits = TableEdits::default();
        // A solid scroll bar takes room of its own; a floating one lies over the last row and takes its click.
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        egui::ScrollArea::both().max_height(max_height).show(ui, |ui| {
            egui::Grid::new("markers-table").striped(true).num_columns(6).show(ui, |ui| {
                ui.strong("Name");
                for (i, name) in ["Start", "End", "Duration", "Type", "Description"].iter().enumerate() {
                    if cols.get(i) {
                        ui.strong(*name);
                    }
                }
                ui.end_row();
                for (index, m) in markers.iter().enumerate() {
                    let picked = self.pick.ids.contains(&m.id);
                    let ctx = CellCtx { picked, only: self.pick.ids == [m.id], now, delay };
                    let cell = |ui: &mut egui::Ui, text: String| hit(ui.selectable_label(picked, text));
                    match &mut self.renaming {
                        Some((id, text)) if *id == m.id => {
                            let edit = ui.add(egui::TextEdit::singleline(text).desired_width(theme::metrics().text_field_standard_width));
                            if self.focus_rename {
                                edit.request_focus();
                                self.focus_rename = false;
                            }
                            // The click that opened this editor, then a second one in it: a double-click.
                            if edit.double_clicked() && self.rename_opened.is_some_and(|t| now - t <= delay) {
                                edits.clicked = Some((index, true, true));
                            }
                            let (esc, enter) = ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
                            if esc {
                                self.renaming = None;
                            } else if enter || edit.lost_focus() {
                                edits.commit_name = Some((m.id, std::mem::take(text)));
                                self.renaming = None;
                            }
                        }
                        _ => {
                            if let Some(double) = cell(ui, m.name.clone()) {
                                edits.clicked = Some((index, double, true));
                            }
                        }
                    }
                    let mut take = |c: Option<bool>| {
                        if let Some(double) = c {
                            edits.clicked = Some((index, double, false));
                        }
                    };
                    if cols.start {
                        take(self.time_cell(ui, m, Edge::Start, time(m.start), ctx, &mut edits.commit_extent));
                    }
                    if cols.end {
                        take(self.time_cell(ui, m, Edge::End, time(m.end.max(m.start)), ctx, &mut edits.commit_extent));
                    }
                    if cols.duration {
                        take(cell(ui, if m.is_point() { String::new() } else { time(m.end - m.start) }));
                    }
                    if cols.kind {
                        take(cell(ui, if m.is_point() { "Point" } else { "Range" }.to_string()));
                    }
                    if cols.description {
                        take(cell(ui, m.description.clone()));
                    }
                    ui.end_row();
                }
            });
        });
        edits
    }

    /// One Start or End cell of row `m`. While the typed edit is open on this cell it is a text
    /// field: Enter commits (into `commit`), Escape or a click elsewhere cancels. A single click on
    /// the cell of the only picked row opens the edit. Returns the cell's click, as `hit` does.
    fn time_cell(
        &mut self,
        ui: &mut egui::Ui,
        m: &Marker,
        edge: Edge,
        label: String,
        ctx: CellCtx,
        commit: &mut Option<(u64, Edge, String)>,
    ) -> Option<bool> {
        match self.typing.take() {
            Some((id, e, mut text)) if id == m.id && e == edge => {
                let edit = ui.add(egui::TextEdit::singleline(&mut text).hint_text(label).desired_width(theme::metrics().text_field_mid_width));
                if self.focus_typing {
                    edit.request_focus();
                    self.focus_typing = false;
                }
                // The click that opened the edit, then a second one in it: a double-click goes to the row.
                let double = edit.double_clicked() && self.typing_opened.is_some_and(|t| ctx.now - t <= ctx.delay);
                let (esc, enter) = ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
                if enter {
                    *commit = Some((id, edge, text));
                } else if !(esc || double || edit.lost_focus()) {
                    self.typing = Some((id, e, text));
                }
                return double.then_some(true);
            }
            other => self.typing = other,
        }
        let clicked = hit(ui.selectable_label(ctx.picked, label));
        if clicked == Some(false) && ctx.only {
            self.typing = Some((m.id, edge, String::new()));
            self.focus_typing = true;
            self.renaming = None;
        }
        clicked
    }
}
