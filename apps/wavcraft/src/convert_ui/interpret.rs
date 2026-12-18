use egui::vec2;

use super::state::RATES;

/// Edit › Interpret Sample Rate…: the rate to relabel the file as, in Hz.
/// `Some(Some(text))` when OK is pressed, `Some(None)` for Cancel.
pub fn interpret_dialog(ctx: &egui::Context, text: &mut String, current: u32) -> Option<Option<String>> {
    let mut out = None;
    egui::Window::new("Interpret Sample Rate").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(
        ctx,
        |ui| {
            ui.label(format!("The file is read as {current} Hz. Samples are not changed: the audio plays faster or slower."));
            ui.horizontal(|ui| {
                ui.label("Interpret as (Hz):");
                ui.add(egui::TextEdit::singleline(text).desired_width(crate::theme::metrics().text_field_narrow_width));
                egui::ComboBox::from_id_salt("interpret-rate").selected_text("Common").show_ui(ui, |ui| {
                    for r in RATES {
                        if ui.selectable_label(false, format!("{r}")).clicked() {
                            *text = r.to_string();
                        }
                    }
                });
            });
            ui.horizontal(|ui| {
                if ui.button("OK").clicked() {
                    out = Some(Some(text.clone()));
                }
                if ui.button("Cancel").clicked() {
                    out = Some(None);
                }
            });
        },
    );
    out
}
