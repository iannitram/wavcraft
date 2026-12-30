//! The Distortion dialog body: the Positive and the Negative curve side by side, each with its
//! Curve Smoothing, the buttons between them that link the two or copy one onto the other, then
//! Time Smoothing, dB Range and Linear Scale.
//!
//! Each graph shows the other curve faintly behind its own. The points are edited with
//! [`curve_edit`](super::curve_edit).

use egui::{Ui, vec2};
use wavcraft_core::effects::distortion::{COUNT, CURVE_SMOOTHING, LINEAR, MAX_POINTS, MIN_POINTS, POINTS, RANGE, TIME_SMOOTHING};

use super::BodyState;
use super::widgets::toggle;
use crate::effect_frame::{group, value_field};
use crate::theme;

mod graph;

/// Side of each graph.
const GRAPH_SIDE: f32 = 230.0;
/// Room right of a graph for its scale, and under it.
const SCALE_ROOM: f32 = 30.0;
/// How far down the buttons between the graphs start.
const BUTTONS_DOWN: f32 = 76.0;
/// Width of the column of buttons between the graphs.
const BETWEEN_W: f32 = 34.0;
/// The narrowest and widest dB Range.
const RANGES: std::ops::RangeInclusive<f64> = -120.0..=-10.0;

/// Draw the Distortion dialog body with side-by-side transfer graphs and shared settings.
pub(super) fn distortion(ui: &mut Ui, v: &mut [f64], state: &mut BodyState) {
    let before = [side_values(v, 0), side_values(v, 1)];
    ui.horizontal_top(|ui| {
        curve_column(ui, v, 0, "Positive");
        ui.allocate_ui(vec2(BETWEEN_W, GRAPH_SIDE), |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(BUTTONS_DOWN);
                ui.toggle_value(&mut state.distortion_linked, "\u{1f517}").on_hover_text("Link the two graphs");
                if ui.button("\u{25b6}").on_hover_text("Copy Positive to Negative").clicked() {
                    copy_side(v, 0);
                }
                if ui.button("\u{25c0}").on_hover_text("Copy Negative to Positive").clicked() {
                    copy_side(v, 1);
                }
            });
        });
        curve_column(ui, v, 1, "Negative");
    });
    if state.distortion_linked {
        // The side just changed leads.
        if side_values(v, 1) != before[1] && side_values(v, 0) == before[0] {
            copy_side(v, 1);
        } else if side_values(v, 0) != before[0] {
            copy_side(v, 0);
        }
    }
    ui.add_space(theme::metrics().space_6);
    group(ui, "Settings", |ui| {
        ui.horizontal(|ui| {
            let label = |ui: &mut Ui, text: &str| ui.label(egui::RichText::new(text).color(theme::pal().text_dim));
            label(ui, "Time Smoothing:");
            value_field(ui, &mut v[TIME_SMOOTHING], 0.0..=100.0, "%", 0);
            label(ui, "dB Range:");
            value_field(ui, &mut v[RANGE], RANGES, "dB", 0);
            toggle(ui, &mut v[LINEAR], "Linear Scale");
        });
    });
}

/// Everything that belongs to one curve: its smoothing, point count and points.
fn side_values(v: &[f64], side: usize) -> [f64; 2 + 2 * MAX_POINTS] {
    let mut out = [0.0; 2 + 2 * MAX_POINTS];
    out[0] = v[CURVE_SMOOTHING[side]];
    out[1] = v[COUNT[side]];
    out[2..].copy_from_slice(&v[POINTS[side]..POINTS[side] + 2 * MAX_POINTS]);
    out
}

/// Copy curve `from` over the other one.
fn copy_side(v: &mut [f64], from: usize) {
    let to = 1 - from;
    v[CURVE_SMOOTHING[to]] = v[CURVE_SMOOTHING[from]];
    v[COUNT[to]] = v[COUNT[from]];
    v.copy_within(POINTS[from]..POINTS[from] + 2 * MAX_POINTS, POINTS[to]);
}

/// Write `points` as curve `side`.
fn store(v: &mut [f64], side: usize, points: &[(f64, f64)]) {
    let n = points.len().clamp(MIN_POINTS, MAX_POINTS);
    v[COUNT[side]] = n as f64;
    for (k, (input, output)) in points.iter().take(n).enumerate() {
        v[POINTS[side] + 2 * k] = *input;
        v[POINTS[side] + 2 * k + 1] = *output;
    }
}

/// Draw one curve column: its title, interactive graph, and Curve Smoothing field.
fn curve_column(ui: &mut Ui, v: &mut [f64], side: usize, title: &str) {
    ui.push_id(title, |ui| {
        ui.vertical(|ui| {
            ui.set_width(GRAPH_SIDE + SCALE_ROOM);
            ui.label(egui::RichText::new(title).color(theme::pal().text_dim));
            graph::graph(ui, v, side);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Curve Smoothing:").color(theme::pal().text_dim));
                value_field(ui, &mut v[CURVE_SMOOTHING[side]], 0.0..=100.0, "%", 0);
            });
        });
    });
}
