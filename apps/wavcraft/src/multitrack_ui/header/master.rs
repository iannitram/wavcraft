//! Pinned master track row at the bottom of the multitrack view (header, lane, playhead, mute, volume).

use egui::{Rect, Sense, Stroke, pos2, vec2};
use wavcraft_core::multitrack::Multitrack;

use crate::theme;

use super::super::menu;
use super::super::state::{FrameActions, FrameMetrics, MtView, header_w};

impl MtView {
    /// The master track, always at the bottom: its own pinned header + fader and mute.
    pub(in super::super) fn draw_master_row(
        &mut self,
        ui: &mut egui::Ui,
        mt: &mut Multitrack,
        fm: &FrameMetrics,
        ph_x: f32,
        actions: &mut FrameActions,
    ) {
        let Some(m) = mt.session.master() else { return };
        let (label, orig_mute, orig_vol) = (m.format.label(), m.mixer.mute, m.mixer.volume_db);
        let (mut mute, mut vol) = (orig_mute, orig_vol);
        let master_h = 56.0;
        let (row, _) = ui.allocate_exact_size(vec2(fm.avail_w, master_h), Sense::hover());
        let header = Rect::from_min_size(row.min, vec2(header_w() - theme::metrics().space_xs, master_h));
        let lane = Rect::from_min_size(pos2(row.left() + header_w(), row.top()), vec2(fm.avail_lane_w, master_h));
        let p = ui.painter();
        p.rect_filled(header, 0.0, theme::pal().track_header_idle);
        p.rect_filled(lane, 0.0, theme::pal().track_lane);
        p.rect_filled(Rect::from_min_size(header.min, vec2(theme::metrics().space_s, master_h)), 0.0, theme::pal().accent);
        ui.painter_at(lane).line_segment([pos2(ph_x, lane.top()), pos2(ph_x, lane.bottom())], Stroke::new(1.5, theme::pal().alert));
        let mut h = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(header.shrink2(vec2(theme::metrics().space_m, theme::metrics().space_s)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        h.spacing_mut().item_spacing = vec2(theme::metrics().space_6, theme::metrics().space_3);
        h.horizontal(|ui| {
            ui.label(egui::RichText::new("Master").strong());
            ui.weak(label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let m_fill = if mute { theme::pal().ok } else { theme::pal().button_off };
                let m_fg = if mute { theme::pal().white } else { theme::pal().text_dim };
                if ui
                    .add_sized([20.0, 18.0], egui::Button::new(egui::RichText::new("M").small().color(m_fg)).fill(m_fill))
                    .on_hover_text("Mute master")
                    .clicked()
                {
                    mute = !mute;
                }
            });
        });
        let mut m_undo_pushed = false;
        h.horizontal(|ui| {
            ui.weak("Vol");
            let dv = ui
                .add(
                    egui::DragValue::new(&mut vol)
                        .speed(0.2)
                        .range(-60.0..=12.0)
                        .fixed_decimals(1)
                        .custom_formatter(|v, _| if v <= -59.9 { "-inf dB".to_string() } else { format!("{v:.1} dB") }),
                )
                .on_hover_text("Master volume in dB (double-click to reset to 0.0 dB)");
            if dv.drag_started() {
                menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                m_undo_pushed = true;
            }
            if dv.double_clicked() {
                if !m_undo_pushed {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    m_undo_pushed = true;
                }
                vol = 0.0;
            } else if dv.changed() && !dv.dragged() && !m_undo_pushed {
                menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            }
            if dv.drag_stopped() {
                actions.vol_drag_ended = true;
            }
        });
        if mute != orig_mute {
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
        }
        let _ = (mt.set_master_mute(mute), mt.set_master_volume_db(vol));
    }
}
