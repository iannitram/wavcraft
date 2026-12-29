//! The FFT Filter dialog body: the drawn response with its warped dB scale, Scale and Spline
//! Curves with a reset button, and FFT Size and Window under Advanced.

use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use wavcraft_core::effects::fft_filter::{
    COUNT, FFT_SIZE, FFT_SIZES, GainCurve, MAX_POINTS, MIN_DB, POINTS, SCALE, SPLINE, WINDOW, WINDOWS, axis, from_axis, points,
};

use super::curve_edit::{CurveScale, edit_points};
use super::widgets::{choice_menu, toggle};
use crate::effect_frame::tick_text;
use crate::theme;

const GRAPH_W: f32 = 560.0;
const GRAPH_H: f32 = 260.0;
/// Room for the dB scale at the right and the frequencies underneath.
const SCALE_ROOM: f32 = 40.0;
const SCALE_UNDER: f32 = 16.0;
/// Radius of a point's handle.
const POINT_R: f32 = 3.5;
/// The graph's frequencies: from 20 Hz (or 0 on the Linear scale) to 24 kHz.
const LOW_HZ: f64 = 20.0;
const HIGH_HZ: f64 = 24_000.0;
/// The level at the graph's top, dB.
const TOP_DB: f64 = 15.0;
/// Where the dB scale is labelled, as in Audition.
const LEVELS: [f64; 14] = [12.0, 6.0, 3.0, 0.0, -3.0, -6.0, -12.0, -18.0, -24.0, -30.0, -39.0, -48.0, -60.0, -78.0];

struct Scale {
    plot: Rect,
    log: bool,
}

impl Scale {
    fn x(&self, hz: f64) -> f32 {
        let part = if self.log { (hz.max(LOW_HZ) / LOW_HZ).ln() / (HIGH_HZ / LOW_HZ).ln() } else { hz / HIGH_HZ };
        self.plot.left() + self.plot.width() * part.clamp(0.0, 1.0) as f32
    }
    fn hz(&self, x: f32) -> f64 {
        let part = f64::from(((x - self.plot.left()) / self.plot.width()).clamp(0.0, 1.0));
        if self.log { LOW_HZ * (HIGH_HZ / LOW_HZ).powf(part) } else { HIGH_HZ * part }
    }
    /// The y of `height` on the effect's gain axis.
    fn y(&self, height: f64) -> f32 {
        self.plot.bottom() - self.plot.height() * (height / axis(TOP_DB)).clamp(0.0, 1.0) as f32
    }
}

impl CurveScale for Scale {
    fn plot(&self) -> Rect {
        self.plot
    }
    fn at(&self, (hz, db): (f64, f64)) -> Pos2 {
        pos2(self.x(hz), self.y(axis(db)))
    }
    fn level(&self, p: Pos2) -> (f64, f64) {
        let part = f64::from(((self.plot.bottom() - p.y) / self.plot.height()).clamp(0.0, 1.0));
        (self.hz(p.x), from_axis(part * axis(TOP_DB)))
    }
}

pub(super) fn fft_filter(ui: &mut Ui, v: &mut [f64]) {
    graph(ui, v);
    ui.add_space(theme::metrics().space_6);
    ui.horizontal(|ui| {
        dim(ui, "Scale:");
        choice_menu(ui, "fft_scale", &mut v[SCALE], &["Logarithmic", "Linear"]);
        toggle(ui, &mut v[SPLINE], "Spline Curves");
        if ui.button("\u{21ba}").on_hover_text("Reset the curve").clicked() {
            store(v, &[(LOW_HZ, 0.0), (HIGH_HZ, 0.0)]);
        }
    });
    egui::CollapsingHeader::new("Advanced").id_salt("fft_advanced").show(ui, |ui| {
        ui.horizontal(|ui| {
            dim(ui, "FFT Size:");
            choice_menu(ui, "fft_size", &mut v[FFT_SIZE], &FFT_SIZES);
            dim(ui, "Window:");
            choice_menu(ui, "fft_window", &mut v[WINDOW], &WINDOWS);
        });
    });
}

fn dim(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).color(theme::pal().text_dim));
}

fn store(v: &mut [f64], pts: &[(f64, f64)]) {
    let n = pts.len().clamp(2, MAX_POINTS);
    v[COUNT] = n as f64;
    for (k, (hz, db)) in pts.iter().take(n).enumerate() {
        v[POINTS + 2 * k] = *hz;
        v[POINTS + 2 * k + 1] = *db;
    }
}

fn graph(ui: &mut Ui, v: &mut [f64]) {
    let pal = theme::pal();
    let m = theme::metrics();
    let (rect, resp) = ui.allocate_exact_size(vec2(GRAPH_W + SCALE_ROOM, GRAPH_H + SCALE_UNDER), Sense::click_and_drag());
    let scale = Scale { plot: Rect::from_min_size(rect.min + vec2(m.space_6, 0.0), vec2(GRAPH_W, GRAPH_H)), log: v[SCALE] < 0.5 };
    let mut pts = points(v);
    if edit_points(ui, &resp, &scale, &mut pts, MAX_POINTS) {
        store(v, &pts);
    }

    let plot = scale.plot;
    let font = FontId::proportional(m.text_9);
    let painter = ui.painter_at(rect);
    painter.rect_filled(plot, 0.0, pal.black);
    let line_at = |hz: f64, word: bool| {
        let x = scale.x(hz);
        painter.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], Stroke::new(1.0, pal.grid));
        if word {
            painter.text(pos2(x, plot.bottom() + m.space_s), Align2::CENTER_TOP, tick_text(hz), font.clone(), pal.text_dim);
        }
    };
    if scale.log {
        for decade in [10.0, 100.0, 1000.0, 10_000.0] {
            for n in 1..10 {
                let hz = decade * f64::from(n);
                if (LOW_HZ..=HIGH_HZ).contains(&hz) {
                    line_at(hz, matches!(n, 1 | 2 | 5));
                }
            }
        }
    } else {
        (1..=12).for_each(|n| line_at(2000.0 * f64::from(n), true));
    }
    for (db, word) in LEVELS.iter().map(|d| (*d, tick_text(*d))).chain([(MIN_DB, "-\u{221e}".to_string())]) {
        let y = scale.y(axis(db));
        painter.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, pal.grid));
        painter.text(pos2(plot.right() + m.space_s, y), Align2::LEFT_CENTER, word, font.clone(), pal.text_dim);
    }
    let curve = GainCurve::from_params(v);
    let line: Vec<Pos2> = (0..=plot.width() as usize)
        .map(|k| {
            let x = plot.left() + k as f32;
            pos2(x, scale.y(curve.height(scale.hz(x))))
        })
        .collect();
    painter.add(egui::Shape::line(line, Stroke::new(1.5, pal.accent)));
    for p in &pts {
        let center = scale.at(*p);
        painter.circle_filled(center, POINT_R, pal.white);
        painter.circle_stroke(center, POINT_R, Stroke::new(m.line_width, pal.black));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_graph_maps_points_there_and_back_on_both_scales() {
        for log in [true, false] {
            let scale = Scale { plot: Rect::from_min_size(pos2(5.0, 7.0), vec2(500.0, 250.0)), log };
            let (hz, db) = scale.level(scale.at((3000.0, -24.0)));
            assert!((hz - 3000.0).abs() < 1.0 && (db + 24.0).abs() < 0.01, "{hz} {db}");
        }
    }
}
