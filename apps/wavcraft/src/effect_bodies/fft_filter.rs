//! The FFT Filter dialog body: the drawn response with its warped dB scale, Scale and Spline
//! Curves with a reset button, and FFT Size and Window under Advanced.

use egui::Ui;
use wavcraft_core::effects::fft_filter::{COUNT, FFT_SIZE, FFT_SIZES, MAX_POINTS, POINTS, SCALE, SPLINE, WINDOW, WINDOWS};

use super::widgets::{choice_menu, toggle};
use crate::theme;

mod graph;

/// Lowest logarithmic graph frequency in Hz (0 Hz on the Linear scale).
const LOW_HZ: f64 = 20.0;
/// Highest graph frequency in Hz.
const HIGH_HZ: f64 = 24_000.0;

/// Draw the FFT Filter dialog body: interactive response graph, scale/spline controls, and
/// advanced FFT settings.
pub(super) fn fft_filter(ui: &mut Ui, v: &mut [f64]) {
    graph::graph(ui, v);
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

/// Draw a dimmed label in the FFT Filter controls row.
fn dim(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).color(theme::pal().text_dim));
}

/// Store control points back into the effect parameter vector.
fn store(v: &mut [f64], pts: &[(f64, f64)]) {
    let n = pts.len().clamp(2, MAX_POINTS);
    v[COUNT] = n as f64;
    for (k, (hz, db)) in pts.iter().take(n).enumerate() {
        v[POINTS + 2 * k] = *hz;
        v[POINTS + 2 * k + 1] = *db;
    }
}
