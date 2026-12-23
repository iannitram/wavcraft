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
    // Two rows of four: a wrapped row is taller than the grid row it is given.
    ui.vertical(|ui| {
        let mut picked: Vec<u32> = fmt.pick().indices().iter().map(|i| u32::from(*i) + 1).collect();
        let mut changed = false;
        for row in [1..=4u32, 5..=8] {
            ui.horizontal(|ui| {
                for n in row {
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
            });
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The centre and size of the run of exactly `text`.
    fn find(shapes: &[egui::epaint::ClippedShape], text: &str) -> Option<egui::Rect> {
        shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == text => Some(t.galley.rect.translate(t.pos.to_vec2())),
            _ => None,
        })
    }

    #[test]
    fn the_eight_inputs_are_two_whole_rows_above_bit_depth() {
        let ctx = egui::Context::default();
        let mut fmt = RecFormat { rate: 48_000, channels: 2, bits: 24, inputs: 0 };
        let mut shapes = Vec::new();
        for _ in 0..3 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                egui::Grid::new("g").num_columns(2).show(ui, |ui| format_rows(ui, &mut fmt));
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        let boxes: Vec<egui::Rect> = (1..=8).filter_map(|n| find(&shapes, &n.to_string())).collect();
        assert_eq!(boxes.len(), 8);
        assert!(boxes[..4].iter().all(|r| (r.center().y - boxes[0].center().y).abs() < 1.0), "{boxes:?}");
        assert!(boxes[4..].iter().all(|r| (r.center().y - boxes[4].center().y).abs() < 1.0), "{boxes:?}");
        assert!(boxes[4].center().y > boxes[0].center().y + 10.0, "{boxes:?}");
        let depth = find(&shapes, "Bit depth:");
        assert!(depth.is_some_and(|d| d.top() >= boxes[7].bottom()), "{depth:?} under {:?}", boxes[7]);
    }
}
