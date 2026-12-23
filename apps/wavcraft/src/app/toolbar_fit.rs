//! The toolbar's right-hand group: beside the command buttons when there is room, else on a row
//! of its own.

use wavcraft_core::settings::LayoutStyle;

use super::WaveApp;
use crate::faces;

impl WaveApp {
    /// Draw the command buttons (`left`, wrapping as needed) and then the right-hand group.
    pub(super) fn toolbar_rows(&mut self, ui: &mut egui::Ui, left: impl FnOnce(&mut Self, &mut egui::Ui)) {
        // The group's width as last drawn.
        let id = egui::Id::new("toolbar-right-width");
        let need = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
        let mut drawn = false;
        ui.horizontal_wrapped(|ui| {
            left(self, ui);
            if ui.available_size_before_wrap().x >= need {
                self.toolbar_right(ui, id);
                drawn = true;
            }
        });
        if !drawn {
            ui.horizontal(|ui| self.toolbar_right(ui, id));
        }
    }

    /// The layout button and the face switch, drawn from the right.
    fn toolbar_right(&mut self, ui: &mut egui::Ui, id: egui::Id) {
        let width = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Workbench Layout").on_hover_text("Switch to two-pane left column + full-width editor layout").clicked() {
                self.settings.layout_style = LayoutStyle::Workbench;
                let _ = self.save_settings();
            }
            ui.separator();
            // The face switch (M1.4): the same choice as the View menu's radios, kept in the
            // settings file. Drawn right-to-left, so Podcast first keeps Studio on its left.
            let mut face_choice = None;
            for (face, label) in faces::FACE_SWITCH.into_iter().rev() {
                if ui.selectable_label(self.face == face, label).clicked() {
                    face_choice = Some(face);
                }
            }
            if let Some(face) = face_choice {
                let r = self.set_face(face);
                self.report(r);
            }
            ui.min_rect().width()
        });
        if ui.data(|d| d.get_temp::<f32>(id)) != Some(width.inner) {
            ui.data_mut(|d| d.insert_temp(id, width.inner));
            ui.ctx().request_repaint();
        }
    }
}
