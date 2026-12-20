use egui::Key;
use wavcraft_core::actions::Editor;
use wavcraft_core::settings::{MarkerColumns, Settings};
use wavcraft_core::{Marker, format_time};

use crate::theme;

use super::state::{MarkersUi, PanelOut, buttons_for, point_range};
use super::time_edit::{Edge, commit_typed_extent};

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
        let cols = settings.marker_columns;
        let (shift, ctrl) = ui.input(|i| (i.modifiers.shift, i.modifiers.command));
        let time = |frame: u64| format_time(frame as usize, rate);
        let (now, delay) = (ui.input(|i| i.time), ui.ctx().options(|o| o.input_options.max_double_click_delay));
        // The clicked row, whether it was a double-click, and whether it was the Name cell.
        let mut clicked: Option<(usize, bool, bool)> = None;
        let mut commit: Option<(u64, String)> = None;
        let mut commit_extent: Option<(u64, Edge, String)> = None;
        egui::ScrollArea::both().show(ui, |ui| {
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
                                clicked = Some((index, true, true));
                            }
                            let (esc, enter) = ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
                            if esc {
                                self.renaming = None;
                            } else if enter || edit.lost_focus() {
                                commit = Some((m.id, std::mem::take(text)));
                                self.renaming = None;
                            }
                        }
                        _ => {
                            if let Some(double) = cell(ui, m.name.clone()) {
                                clicked = Some((index, double, true));
                            }
                        }
                    }
                    let mut take = |c: Option<bool>| {
                        if let Some(double) = c {
                            clicked = Some((index, double, false));
                        }
                    };
                    if cols.start {
                        take(self.time_cell(ui, m, Edge::Start, time(m.start), ctx, &mut commit_extent));
                    }
                    if cols.end {
                        take(self.time_cell(ui, m, Edge::End, time(m.end.max(m.start)), ctx, &mut commit_extent));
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
        // The picked markers: Delete, Merge, conversions, and one marker's colour and description.
        let picked_ids: Vec<u64> = self.pick.indices(&markers).iter().filter_map(|&i| markers.id_at(i)).collect();
        ui.separator();
        let mut merge = false;
        let mut delete = false;
        let mut to_range = false;
        let mut to_point = false;
        let mut set_color = None;
        let mut set_desc: Option<(u64, String)> = None;
        let enabled = buttons_for(&markers, &self.pick);
        ui.horizontal(|ui| {
            delete = ui.add_enabled(enabled.delete, egui::Button::new("Delete")).clicked();
            merge = ui.add_enabled(enabled.merge, egui::Button::new("Merge")).on_hover_text("Make the picked markers one range").clicked();
            to_range = ui.add_enabled(enabled.to_range, egui::Button::new("To Range")).clicked();
            to_point = ui.add_enabled(enabled.to_point, egui::Button::new("To Point")).clicked();
            if let [id] = picked_ids[..] {
                let current = markers.iter().find(|m| m.id == id).map_or(0, |m| m.color);
                if ui.selectable_label(current == 0, "No colour").clicked() {
                    set_color = Some((id, 0u8));
                }
                for (n, (name, c)) in wavcraft_core::PALETTE.iter().enumerate() {
                    let n = (n + 1) as u8;
                    let swatch = egui::RichText::new(if current == n { "\u{25cf}" } else { "\u{25cb}" }).color(theme::rgb(c[0], c[1], c[2]));
                    if ui.button(swatch).on_hover_text(*name).clicked() {
                        set_color = Some((id, n));
                    }
                }
            }
        });
        if let [id] = picked_ids[..] {
            let stored = markers.iter().find(|m| m.id == id).map(|m| m.description.clone()).unwrap_or_default();
            if self.desc_edit.as_ref().is_none_or(|(i, _)| *i != id) {
                self.desc_edit = Some((id, stored.clone()));
            }
            if let Some((_, text)) = self.desc_edit.as_mut() {
                ui.horizontal(|ui| {
                    ui.label("Description");
                    let edit = ui.add(egui::TextEdit::multiline(text).desired_rows(2).desired_width(f32::INFINITY));
                    if edit.lost_focus() && *text != stored {
                        set_desc = Some((id, text.clone()));
                    }
                });
            }
        } else {
            self.desc_edit = None;
        }
        if delete {
            editor.delete_markers(&picked_ids);
            self.pick.ids.clear();
            self.renaming = None;
            self.typing = None;
            self.desc_edit = None;
        }
        if merge {
            editor.merge_markers(&picked_ids);
            self.pick.ids.retain(|i| editor.history.current().markers().index_of(*i).is_some());
        }
        if let [id] = picked_ids[..] {
            if to_range {
                let start = markers.iter().find(|m| m.id == id).map_or(0, |m| m.start);
                let len = editor.history.current().len_frames();
                editor.set_marker_extent(id, point_range(start, rate, len));
            } else if to_point && let Some(m) = markers.iter().find(|m| m.id == id) {
                editor.set_marker_extent(id, m.start..m.start);
            }
        }
        if let Some((id, n)) = set_color {
            editor.set_marker_color(id, n);
        }
        if let Some((id, text)) = set_desc {
            editor.set_marker_description(id, &text);
            self.desc_edit = None;
        }
        if let Some((index, double, name)) = clicked {
            out.select = self.row_click(&markers, index, shift, ctrl, double, name);
            self.rename_opened = (self.renaming.is_some() && self.focus_rename).then_some(now);
            self.typing_opened = (self.typing.is_some() && self.focus_typing).then_some(now);
        }
        // A typed edit ends when the pick is no longer that one marker alone.
        if self.typing.as_ref().is_some_and(|(id, _, _)| self.pick.ids != [*id]) {
            self.typing = None;
        }
        if let Some((id, name)) = commit {
            editor.rename_marker(id, &name);
        }
        if let Some((id, edge, text)) = commit_extent {
            commit_typed_extent(editor, id, edge, &text);
        }
        out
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
