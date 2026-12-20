//! Track header row 1: track name (with inline rename) and M/S/R/I toggle buttons.

use egui::Sense;
use wavcraft_core::multitrack::Multitrack;

use crate::theme;

use super::super::super::menu;
use super::super::super::state::{FrameActions, MtView, note};
use super::super::{TrackHeaderEdits, TrackHeaderInfo};

impl MtView {
    /// Row 1: Track name (inline rename on double-click) and M / S / R / I toggle buttons.
    pub(super) fn draw_name_and_toggles_row(
        &mut self,
        h: &mut egui::Ui,
        mt: &mut Multitrack,
        info: &TrackHeaderInfo,
        edits: &mut TrackHeaderEdits,
        actions: &mut FrameActions,
    ) {
        let id = info.id;
        h.horizontal(|ui| {
            if let Some((rid, text)) = self.rename.as_mut().filter(|(rid, _)| *rid == id) {
                let resp = ui.add(egui::TextEdit::singleline(text).desired_width(theme::metrics().multitrack_track_name_width));
                resp.request_focus();
                let (enter, esc) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
                if enter {
                    let to = text.clone();
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.rename_track(*rid, &to));
                    self.rename = None;
                } else if esc {
                    self.rename = None;
                }
            } else {
                let l = ui.add(egui::Label::new(egui::RichText::new(&info.name).strong()).truncate().sense(Sense::click()));
                if l.clicked() {
                    self.selected = Some(id);
                }
                if l.double_clicked() {
                    self.rename = Some((id, info.name.clone()));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !info.is_bus {
                    if header_toggle_btn(ui, "I", edits.mon, theme::pal().white, theme::pal().accent, "Input monitor") {
                        edits.mon = !edits.mon;
                    }
                    if header_toggle_btn(ui, "R", edits.arm, theme::pal().white, theme::pal().alert, "Arm track for recording") {
                        edits.arm = !edits.arm;
                    }
                } else {
                    ui.label(egui::RichText::new("BUS").small().color(theme::pal().accent));
                }
                if header_toggle_btn(ui, "S", edits.solo, theme::pal().black, theme::pal().caution, "Solo track") {
                    edits.solo = !edits.solo;
                }
                if header_toggle_btn(ui, "M", edits.mute, theme::pal().white, theme::pal().ok, "Mute track") {
                    edits.mute = !edits.mute;
                }
            });
        });
    }
}

/// Render a square 18x18 track-header toggle button (M/S/R/I) and return `true` when clicked.
fn header_toggle_btn(ui: &mut egui::Ui, label: &str, active: bool, fg: egui::Color32, fill: egui::Color32, tip: &str) -> bool {
    let btn = egui::Button::new(egui::RichText::new(label).small().color(if active { fg } else { theme::pal().text_dim })).fill(if active {
        fill
    } else {
        theme::pal().button_off
    });
    ui.add_sized([18.0, 18.0], btn).on_hover_text(tip).clicked()
}
