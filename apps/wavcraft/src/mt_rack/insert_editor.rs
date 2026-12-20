//! Floating live parameter editor window for real-time Multitrack Track Inserts.

mod widgets;

use wavcraft_core::multitrack::Multitrack;

use super::state::MtRackState;
use crate::theme;

use widgets::{draw_insert_eq_graph, draw_plugin_param};

impl MtRackState {
    /// Floating parameter editor window for the currently open real-time Track Insert.
    /// Returns `true` if any insert parameter or bypass changed.
    pub fn insert_editor_ui(&mut self, ctx: &egui::Context, mt: &mut Multitrack) -> bool {
        let Some(ed) = self.open_insert.clone() else { return false };
        let Some(tr) = mt.session.track(ed.track) else {
            self.open_insert = None;
            return false;
        };
        let Some(Some(ins_snap)) = tr.mixer.inserts.get(ed.slot) else {
            self.open_insert = None;
            return false;
        };
        let Some(info) = soundcraft_dsp::plugin_info(&ins_snap.plugin) else {
            self.open_insert = None;
            return false;
        };
        let track_name = tr.name.clone();
        let mut edited = false;
        let mut open = true;
        let title = format!("Track Effect - {} ({}, Slot {})", info.name, track_name, ed.slot + 1);
        egui::Window::new(title)
            .id(egui::Id::new(("mt_insert_editor", ed.track.0, ed.slot)))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                let Some(tr) = mt.session.track_mut(ed.track) else { return };
                let Some(Some(ins)) = tr.mixer.inserts.get_mut(ed.slot) else { return };
                if info.id == "eq_7band" || info.id == "eq_1band" {
                    draw_insert_eq_graph(ui, info, ins);
                    ui.add_space(theme::metrics().space_6);
                }
                egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                    egui::Grid::new(("mt_insert_params", ed.track.0, ed.slot)).num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
                        for p in info.params {
                            let cur = ins.params.get(p.id).copied().unwrap_or(p.default);
                            let mut val = cur;
                            ui.label(p.name);
                            draw_plugin_param(ui, p, &mut val);
                            if (val - cur).abs() > 1e-6 {
                                ins.params.insert(p.id.to_string(), p.clamp(val));
                                edited = true;
                            }
                            ui.end_row();
                        }
                    });
                });
                ui.add_space(theme::metrics().space_6);
                ui.separator();
                ui.horizontal(|ui| {
                    let pal = theme::pal();
                    let active = ins.active && !ins.bypass;
                    let fill = if active { pal.ok } else { pal.button_off };
                    let fg = if active { pal.white } else { pal.text_dim };
                    if ui.add(egui::Button::new(egui::RichText::new("Power").color(fg)).small().fill(fill)).clicked() {
                        ins.bypass = !ins.bypass;
                        ins.active = true;
                        edited = true;
                    }
                    if ui.small_button("Reset").clicked() {
                        ins.params.clear();
                        edited = true;
                    }
                });
            });
        if !open {
            self.open_insert = None;
        }
        edited
    }
}
