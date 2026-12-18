//! Drawing the Noise Reduction dialog's graph and Select Entire File button.

use egui::{Align2, FontId, Sense, Shape, Stroke, pos2, vec2};
use wavcraft_core::noise::NoisePrint;

use super::graph::{GRAPH_H, GRAPH_W, GraphData, graph_data, line_points, x_of, y_of};
use crate::theme;

/// Draw the graph (or the no-print note) and the Select Entire File button; true when the
/// button was clicked this frame.
pub fn section(ui: &mut egui::Ui, params: &[f64], print: Option<&NoisePrint>) -> bool {
    let m = theme::metrics();
    ui.add_space(m.space_6);
    match graph_data(print, params) {
        Some(data) => draw_graph(ui, &data),
        None => {
            ui.label("No noise print yet. Select some noise and use Capture Noise Print (Shift+P).");
        }
    }
    ui.add_space(m.space_s);
    ui.button("Select Entire File").clicked()
}

fn draw_graph(ui: &mut egui::Ui, data: &GraphData) {
    let (rect, _) = ui.allocate_exact_size(vec2(GRAPH_W, GRAPH_H), Sense::hover());
    let painter = ui.painter_at(rect);
    let pal = theme::pal();
    painter.rect_filled(rect, 0.0, pal.well);
    let at = |x: f32, y: f32| pos2(rect.left() + x, rect.top() + y);
    let font = FontId::monospace(theme::metrics().text_9);
    for db in [-20.0, -40.0, -60.0, -80.0, -100.0] {
        let y = y_of(db);
        painter.line_segment([at(0.0, y), at(GRAPH_W, y)], Stroke::new(1.0, pal.grid));
        painter.text(at(2.0, y), Align2::LEFT_BOTTOM, format!("{db:.0}"), font.clone(), pal.canvas_text);
    }
    let nyquist = f64::from(data.sample_rate) / 2.0;
    for hz in [100.0, 1000.0, 10_000.0] {
        if let Some(x) = x_of(hz, nyquist).filter(|_| hz < nyquist) {
            painter.line_segment([at(x, 0.0), at(x, GRAPH_H)], Stroke::new(1.0, pal.grid));
        }
    }
    let lines = [(&data.print_db, pal.text_dim), (&data.threshold_db, pal.accent)];
    for (db, color) in lines {
        let pts = line_points(db, data.sample_rate).into_iter().map(|(x, y)| at(x, y)).collect();
        painter.add(Shape::line(pts, Stroke::new(1.5, color)));
    }
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, pal.divider), egui::StrokeKind::Inside);
    ui.horizontal(|ui| {
        ui.colored_label(pal.text_dim, "Print");
        ui.colored_label(pal.accent, "Threshold");
    });
}
