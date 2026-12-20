//! Unit tests for clip waveform gain scaling and degenerate waveform rendering guards.

use egui::{Rect, pos2};

use crate::theme;

use super::peaks::{SourcePeaks, clip_gain_scale, draw_clip_waveform};

#[test]
fn clip_gain_scale_handles_finite_and_non_finite_db() {
    assert_eq!(clip_gain_scale(0.0), 1.0);
    assert!((clip_gain_scale(6.0) - 1.9953).abs() < 1e-3);
    assert_eq!(clip_gain_scale(60.0), 8.0, "a huge boost is clamped to the drawing limit");
    assert_eq!(clip_gain_scale(f32::NAN), 1.0);
    assert_eq!(clip_gain_scale(f32::INFINITY), 1.0);
    assert_eq!(clip_gain_scale(f32::NEG_INFINITY), 1.0);
}

#[test]
fn draw_clip_waveform_handles_empty_peaks_and_nan_gain() {
    let empty = SourcePeaks { channels: 2, frames: 0, sample_rate: 48_000, bins_per_sec: 250.0, peaks: Vec::new() };
    let one = SourcePeaks { channels: 1, frames: 4, sample_rate: 48_000, bins_per_sec: 250.0, peaks: vec![vec![(-0.5, 0.5), (-0.25, 0.25)]] };
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let body = Rect::from_min_max(pos2(0.0, 0.0), pos2(120.0, 40.0));
        let colour = theme::rgb(128, 128, 128);
        draw_clip_waveform(ui.painter(), body, &empty, 0, 0, 0.0, colour);
        draw_clip_waveform(ui.painter(), body, &one, 0, 1000, f32::NAN, colour);
    });
    output.textures_delta.clear();
}
