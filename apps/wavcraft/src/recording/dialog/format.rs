//! Format selection rows (sample rate, channels, inputs, bit depth) for the New Recording dialog.

use wavcraft_core::record::RecFormat;

pub(super) fn format_rows(ui: &mut egui::Ui, fmt: &mut RecFormat) {
    ui.label("Sample rate:");
    egui::ComboBox::from_id_salt("rec-rate").selected_text(format!("{} Hz", fmt.rate)).show_ui(ui, |ui| {
        for r in RecFormat::RATES {
            ui.selectable_value(&mut fmt.rate, r, format!("{r} Hz"));
        }
    });
    ui.end_row();
    ui.label("Channels:");
    egui::ComboBox::from_id_salt("rec-ch").selected_text(channel_label(fmt.channels)).show_ui(ui, |ui| {
        for n in 1..=8u16 {
            if ui.selectable_value(&mut fmt.channels, n, channel_label(n)).clicked() {
                fmt.inputs = 0;
            }
        }
    });
    ui.end_row();
    ui.label("Inputs:");
    ui.horizontal_wrapped(|ui| {
        let mut picked: Vec<u32> = fmt.pick().indices().iter().map(|i| u32::from(*i) + 1).collect();
        let mut changed = false;
        for n in 1..=8u32 {
            let mut on = picked.contains(&n);
            if ui.checkbox(&mut on, n.to_string()).changed() {
                if on {
                    picked.push(n);
                } else if picked.len() > 1 {
                    picked.retain(|p| *p != n);
                }
                changed = true;
            }
        }
        if changed && let Ok(f) = fmt.with_inputs(&picked) {
            *fmt = f;
        }
    });
    ui.end_row();
    ui.label("Bit depth:");
    egui::ComboBox::from_id_salt("rec-bits")
        .selected_text(if fmt.bits == 32 { "32-bit float".to_string() } else { format!("{}-bit", fmt.bits) })
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut fmt.bits, 16, "16-bit");
            ui.selectable_value(&mut fmt.bits, 24, "24-bit");
            ui.selectable_value(&mut fmt.bits, 32, "32-bit float");
        });
    ui.end_row();
}

fn channel_label(channels: u16) -> String {
    match channels {
        1 => "Mono".to_string(),
        2 => "Stereo".to_string(),
        n => format!("{n} channels"),
    }
}
