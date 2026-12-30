//! Editor empty-state screen and panel header helper functions.

use crate::app::*;

/// The width a panel's body needs to show whole in a side column, in points.
pub(in crate::app) fn panel_body_width(id: &str) -> f32 {
    match id {
        "rack" => 460.0,
        "match" => 340.0,
        "findings" | "transcript" => 320.0,
        "playlist" => 280.0,
        _ => 240.0,
    }
}

/// The ≡ button of a panel's header and its menu (A048); the id of the item clicked, if any.
pub(in crate::app) fn panel_menu_button(ui: &mut egui::Ui, maximized: bool, id: &str) -> Option<&'static str> {
    let mut chosen = None;
    ui.menu_button("≡", |ui| {
        for item in panels::menu(id, maximized) {
            if ui.button(item.label).clicked() {
                chosen = Some(item.id);
                ui.close();
            }
        }
    });
    chosen
}

impl WaveApp {
    /// Draw the empty Waveform Editor canvas with gridlines and Open/New/Multitrack buttons.
    pub(in crate::app) fn editor_empty_state(&mut self, ui: &mut egui::Ui, painter: &egui::Painter, full: Rect) {
        // Paint a visible stereo empty Waveform workspace with green dB gridlines and centerlines.
        let m = theme::metrics();
        let ruler_r = Rect::from_min_max(full.min, pos2(full.right(), (full.top() + m.ruler_height).min(full.bottom())));
        painter.rect_filled(ruler_r, 0.0, theme::pal().ruler);
        painter.line_segment(
            [pos2(full.left(), ruler_r.bottom()), pos2(full.right(), ruler_r.bottom())],
            Stroke::new(m.line_width, theme::pal().divider),
        );
        let body_top = ruler_r.bottom();
        let body_h = (full.bottom() - body_top).max(m.control_height);
        let split_y = body_top + body_h * 0.5;
        for ch in 0..2 {
            let top = body_top + ch as f32 * (body_h * 0.5);
            let lane_h = body_h * 0.5;
            for frac in [0.15_f32, 0.30, 0.70, 0.85] {
                let y = top + lane_h * frac;
                painter.line_segment([pos2(full.left(), y), pos2(full.right(), y)], Stroke::new(m.line_width, theme::pal().grid));
            }
            let zero_y = top + lane_h * 0.5;
            painter.line_segment(
                [pos2(full.left(), zero_y), pos2(full.right(), zero_y)],
                Stroke::new(m.line_width, theme::with_alpha(theme::pal().alert, 90)),
            );
        }
        painter.line_segment([pos2(full.left(), split_y), pos2(full.right(), split_y)], Stroke::new(m.line_width, theme::pal().divider));
        let mut open_clicked = false;
        let mut new_clicked = false;
        let mut mt_clicked = false;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(egui::Layout::centered_and_justified(egui::Direction::TopDown)));
        let top_pad = (full.height() * 0.34).max(m.space_l);
        // The canvas is black in Classic, where the chrome's text colours cannot be read.
        child.visuals_mut().weak_text_color = Some(theme::pal().canvas_text);
        child.visuals_mut().widgets.noninteractive.fg_stroke.color = theme::pal().canvas_text;
        child.vertical_centered(|ui| {
            ui.add_space(top_pad);
            ui.heading("Waveform Editor");
            ui.add_space(m.space_s);
            ui.weak(match self.face {
                settings::Face::Studio => "Open or drop an audio file here, or double-click the Files panel to import.",
                settings::Face::Podcast => "Open or drop an audio file here, or press Record.",
            });
            ui.add_space(m.space_m);
            ui.horizontal(|ui| {
                let row_pad = (ui.available_width() * 0.3).max(m.space_m);
                ui.add_space(row_pad);
                open_clicked = ui.button("Open Audio File…").clicked();
                new_clicked = ui.button("New Audio File…").clicked();
                if v1::offered(Feature::Multitrack) {
                    mt_clicked = ui.button("Switch to Multitrack").clicked();
                }
            });
        });
        if open_clicked {
            self.pick_file(ui.ctx());
        } else if new_clicked {
            self.new_audio = Some(NewAudio::default());
        } else if mt_clicked {
            if self.mtv.mt.is_none() {
                self.mtv.open_dialog();
            } else {
                self.mtv.show = true;
                self.cdv.show = false;
                self.workbench_center_tab = WorkbenchCenterTab::Editor;
            }
        }
    }
}
