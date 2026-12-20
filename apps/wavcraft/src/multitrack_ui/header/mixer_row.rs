//! Row 2 of the pinned track header: volume (dB), pan, channel format badge, and track menu.

use wavcraft_core::multitrack::Multitrack;

use super::super::menu;
use super::super::state::{FrameActions, MtView};
use super::{TrackHeaderEdits, TrackHeaderInfo};

impl MtView {
    /// Row 2: Volume and pan drag values, channel format badge, and `...` track context menu.
    pub(super) fn draw_vol_pan_row(
        &mut self,
        h: &mut egui::Ui,
        mt: &mut Multitrack,
        info: &TrackHeaderInfo,
        edits: &mut TrackHeaderEdits,
        actions: &mut FrameActions,
    ) {
        let id = info.id;
        let mut vol_undo_pushed = false;
        h.horizontal(|ui| {
            ui.weak("Vol");
            let vol_dv = ui
                .add(egui::DragValue::new(&mut edits.vol).speed(0.2).range(-60.0..=12.0).fixed_decimals(1).suffix(" dB"))
                .on_hover_text("Track volume (drag to change; double-click to reset to 0 dB)");
            if vol_dv.drag_started() {
                menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                vol_undo_pushed = true;
            }
            if vol_dv.double_clicked() {
                if !vol_undo_pushed {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    vol_undo_pushed = true;
                }
                edits.vol = 0.0;
            } else if vol_dv.changed() && !vol_dv.dragged() && !vol_undo_pushed {
                menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                vol_undo_pushed = true;
            }
            if vol_dv.drag_stopped() {
                actions.vol_drag_ended = true;
            }
            let pan_text = if edits.pan.abs() < 0.01 {
                "C".to_string()
            } else if edits.pan < 0.0 {
                format!("L{:.0}", -edits.pan * 100.0)
            } else {
                format!("R{:.0}", edits.pan * 100.0)
            };
            ui.weak("Pan");
            let pan_dv = ui
                .add(egui::DragValue::new(&mut edits.pan).speed(0.02).range(-1.0..=1.0).custom_formatter(|_, _| pan_text.clone()))
                .on_hover_text("Track pan (-100% L to +100% R; double-click to center)");
            if pan_dv.drag_started() {
                menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            }
            if pan_dv.changed() {
                if !pan_dv.dragged() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                }
                edits.pan_changed = true;
            }
            if pan_dv.double_clicked() {
                menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                edits.pan = 0.0;
                edits.pan_changed = true;
            }
            if pan_dv.drag_stopped() {
                actions.vol_drag_ended = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("...", |ui| {
                    if ui.button("Rename Track").clicked() {
                        self.rename = Some((id, info.name.clone()));
                        ui.close();
                    }
                    if ui.button("Reset Track Height").clicked() {
                        self.track_heights.remove(&id);
                        ui.close();
                    }
                    if ui.button("Remove Track").clicked() {
                        actions.remove = Some(id);
                        ui.close();
                    }
                });
                let short_fmt = match info.chans {
                    1 => "Mo",
                    2 => "St",
                    _ => info.fmt_label,
                };
                ui.weak(short_fmt).on_hover_text(format!("{} ({} channel(s))", info.fmt_label, info.chans));
            });
        });
    }
}
