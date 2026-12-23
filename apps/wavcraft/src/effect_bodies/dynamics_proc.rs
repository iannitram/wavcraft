//! Effect dialog body for Dynamics Processing.

use egui::{Align2, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};

use super::widgets::{choice_menu, count_menu, toggle};
use super::{BodyState, LABEL_W, TRANSFER_MARGIN, TRANSFER_SIDE};
use crate::effect_frame::{SLIDER_W, group, row_label, slider_row, tick_slider, tick_text, value_field};
use crate::theme;

/// Dynamics Processing: a Dynamics tab (the transfer graph, Spline Curves, Make-Up Gain and the
/// segment table) and a Settings tab (General, Level Detector, Gain Processor, Band Limiting).
pub(super) fn dynamics_processing(ui: &mut Ui, v: &mut [f64], state: &mut BodyState) {
    use wavcraft_core::effects::compressors::{Curve, dynproc as dp};
    let pal = theme::pal();
    ui.horizontal(|ui| {
        for (t, name) in ["Dynamics", "Settings"].iter().enumerate() {
            if ui.selectable_label(state.dynproc_tab == t, *name).clicked() {
                state.dynproc_tab = t;
            }
        }
    });
    if state.dynproc_tab == 1 {
        group(ui, "General", |ui| {
            slider_row(ui, "Look-Ahead Time:", LABEL_W, &mut v[dp::LOOKAHEAD], 0.0..=500.0, &[0.0, 100.0, 200.0, 300.0, 400.0, 500.0], "ms", 0);
            ui.horizontal(|ui| {
                ui.add_space(LABEL_W);
                toggle(ui, &mut v[dp::NOISE_GATING], "Noise Gating (if expanding more than 50:1)");
            });
        });
        group(ui, "Level Detector", |ui| {
            slider_row(ui, "Input Gain:", LABEL_W, &mut v[dp::INPUT_GAIN], -40.0..=40.0, &[-40.0, -20.0, 0.0, 20.0, 40.0], "dB", 0);
            slider_row(ui, "Attack Time:", LABEL_W, &mut v[dp::LD_ATTACK], 0.0..=500.0, &[0.0, 100.0, 200.0, 300.0, 400.0, 500.0], "ms", 0);
            slider_row(ui, "Release Time:", LABEL_W, &mut v[dp::LD_RELEASE], 0.0..=2000.0, &[0.0, 500.0, 1000.0, 1500.0, 2000.0], "ms", 0);
            ui.horizontal(|ui| {
                ui.add_space(LABEL_W);
                ui.radio_value(&mut v[dp::DETECTOR], 0.0, "Peak");
                ui.radio_value(&mut v[dp::DETECTOR], 1.0, "RMS");
            });
        });
        group(ui, "Gain Processor", |ui| {
            slider_row(ui, "Output Gain:", LABEL_W, &mut v[dp::OUTPUT_GAIN], -40.0..=40.0, &[-40.0, -20.0, 0.0, 20.0, 40.0], "dB", 0);
            slider_row(ui, "Attack Time:", LABEL_W, &mut v[dp::GP_ATTACK], 0.0..=500.0, &[0.0, 100.0, 200.0, 300.0, 400.0, 500.0], "ms", 0);
            slider_row(ui, "Release Time:", LABEL_W, &mut v[dp::GP_RELEASE], 0.0..=2000.0, &[0.0, 500.0, 1000.0, 1500.0, 2000.0], "ms", 0);
            ui.horizontal(|ui| {
                ui.add_space(LABEL_W);
                toggle(ui, &mut v[dp::LINK], "Link Channels");
            });
        });
        group(ui, "Band Limiting", |ui| {
            for (label, i) in [("Low Cutoff:", dp::LOW_CUT), ("High Cutoff:", dp::HIGH_CUT)] {
                ui.horizontal(|ui| {
                    row_label(ui, label, LABEL_W);
                    tick_slider(ui, &mut v[i], 20.0..=24_000.0, &[20.0, 200.0, 2000.0, 20_000.0], SLIDER_W, true);
                    value_field(ui, &mut v[i], 20.0..=24_000.0, "Hz", 0);
                });
            }
        });
        return;
    }
    // The transfer graph: input dB across, output dB up, both -100 to 0.
    let curve = Curve::from_params(v);
    let side = TRANSFER_SIDE;
    let (rect, _) = ui.allocate_exact_size(vec2(side + TRANSFER_MARGIN, side + TRANSFER_MARGIN), Sense::hover());
    let plot = Rect::from_min_size(rect.min, vec2(side, side));
    let painter = ui.painter_at(rect);
    painter.rect_filled(plot, 0.0, pal.background);
    let at = |x_db: f64, y_db: f64| {
        pos2(plot.left() + plot.width() * ((x_db + 100.0) / 100.0) as f32, plot.top() + plot.height() * (-y_db / 100.0).clamp(0.0, 1.0) as f32)
    };
    for k in 0..=10 {
        let d = -10.0 * k as f64;
        painter.line_segment([at(d, 0.0), at(d, -100.0)], Stroke::new(1.0, pal.grid));
        painter.line_segment([at(-100.0, d), at(0.0, d)], Stroke::new(1.0, pal.grid));
        painter.text(
            at(0.0, d) + vec2(theme::metrics().space_s, 0.0),
            Align2::LEFT_CENTER,
            tick_text(d),
            FontId::proportional(theme::metrics().text_9),
            pal.text_dim,
        );
    }
    painter.line_segment([at(-100.0, -100.0), at(0.0, 0.0)], Stroke::new(1.0, pal.hairline));
    let pts: Vec<_> = (0..=side as usize)
        .map(|k| {
            let x = -100.0 + 100.0 * k as f64 / f64::from(side);
            at(x, curve.out_db(x).max(-100.0))
        })
        .collect();
    painter.add(egui::Shape::line(pts, Stroke::new(1.5, pal.ok)));
    ui.horizontal(|ui| {
        toggle(ui, &mut v[dp::SPLINE], "Spline Curves");
        row_label(ui, "Make-Up Gain:", 90.0);
        value_field(ui, &mut v[dp::MAKEUP], -40.0..=40.0, "dB", 1);
        row_label(ui, "Thresholds:", 70.0);
        count_menu(ui, "dynproc_points", &mut v[dp::POINTS], 1, 4);
    });
    let n = v[dp::POINTS].round().clamp(1.0, 4.0) as usize;
    egui::Grid::new("dynproc_segments").striped(true).show(ui, |ui| {
        for h in ["Segment", "Ratio", "Type", "Threshold"] {
            ui.label(egui::RichText::new(h).color(pal.text_dim));
        }
        ui.end_row();
        for s in 0..=n {
            ui.label(format!("{}", s + 1));
            let ti = dp::SEGMENT + 2 * s;
            value_field(ui, &mut v[ti + 1], 1.0..=dp::INFINITE, ":1", 2);
            choice_menu(ui, &format!("dynproc_type_{s}"), &mut v[ti], &["Neutral", "Compressor", "Expander"]);
            let (word, k) = if s == 0 { ("Above", 0) } else { ("Below", s - 1) };
            ui.horizontal(|ui| {
                ui.label(word);
                value_field(ui, &mut v[dp::THRESHOLD + k], -100.0..=0.0, "dB", 2);
            });
            ui.end_row();
        }
    });
}
