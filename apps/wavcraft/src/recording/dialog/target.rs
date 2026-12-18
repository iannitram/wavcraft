//! Record-to mode and target channel rows when a document is open.

use wavcraft_core::doc::rec_edit::{RecMode, RecTarget};

pub(super) fn target_rows(ui: &mut egui::Ui, mode: &mut Option<RecMode>, target: &mut RecTarget) {
    ui.label("Record to:");
    egui::ComboBox::from_id_salt("rec-into").selected_text(mode_label(*mode)).show_ui(ui, |ui| {
        for m in [None, Some(RecMode::Insert), Some(RecMode::Replace), Some(RecMode::Punch)] {
            ui.selectable_value(mode, m, mode_label(m));
        }
    });
    ui.end_row();
    if mode.is_some() {
        ui.label("Channels:");
        egui::ComboBox::from_id_salt("rec-target")
            .selected_text(match target {
                RecTarget::Both => "Both",
                RecTarget::Left => "Left only",
                RecTarget::Right => "Right only",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(target, RecTarget::Both, "Both");
                ui.selectable_value(target, RecTarget::Left, "Left only");
                ui.selectable_value(target, RecTarget::Right, "Right only");
            });
        ui.end_row();
    }
}

fn mode_label(mode: Option<RecMode>) -> &'static str {
    match mode {
        None => "A new file",
        Some(RecMode::Insert) => "Insert at the cursor",
        Some(RecMode::Replace) => "Replace the selection (or from the cursor)",
        Some(RecMode::Punch) => "Punch in over the selection",
    }
}
