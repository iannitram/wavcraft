use wavcraft_core::effects::{ParamDesc, ParamKind};

/// The control for one setting, by kind.
pub(super) fn control(ui: &mut egui::Ui, desc: &ParamDesc, value: &mut f64) {
    match desc.kind {
        ParamKind::Choice => {
            let selected = desc.choices.get(*value as usize).copied().unwrap_or("");
            egui::ComboBox::from_id_salt(desc.id).selected_text(selected).show_ui(ui, |ui| {
                for (n, name) in desc.choices.iter().enumerate() {
                    ui.selectable_value(value, n as f64, *name);
                }
            });
        }
        ParamKind::Db | ParamKind::Percent | ParamKind::Time | ParamKind::Frequency | ParamKind::Number => {
            let mut slider = egui::Slider::new(value, desc.min..=desc.max).clamping(egui::SliderClamping::Always);
            if matches!(desc.kind, ParamKind::Number | ParamKind::Frequency) && desc.min > 0.0 {
                slider = slider.logarithmic(true);
            }
            if !desc.unit.is_empty() {
                slider = slider.suffix(format!(" {}", desc.unit));
            }
            ui.add(slider);
        }
    }
}
