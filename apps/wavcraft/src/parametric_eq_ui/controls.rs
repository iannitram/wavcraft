//! Precision/range options row and footer transport controls for the Parametric EQ dialog.

use egui::vec2;
use wavcraft_core::effects::peq;

use crate::effect_dialog::Answer;
use crate::theme;

use super::PeqUiState;

/// Draws the options row: Constant Q / Width, Ultra-Quiet precision toggle, and 30/96 dB display range.
pub(super) fn draw_options_row(ui: &mut egui::Ui, values: &mut [f64]) {
    let pal = theme::pal();
    ui.horizontal(|ui| {
        ui.add_space(theme::metrics().eq_gain_gap);
        ui.label(egui::RichText::new("Constant:").color(pal.text_dim));
        let mut const_w = values[peq::CONSTANT_WIDTH] >= 0.5;
        if ui.radio(!const_w, "Q").clicked() {
            const_w = false;
        }
        if ui.radio(const_w, "Width").clicked() {
            const_w = true;
        }
        values[peq::CONSTANT_WIDTH] = if const_w { 1.0 } else { 0.0 };

        ui.add_space(theme::metrics().space_16);
        let mut uq = values[peq::ULTRA_QUIET] >= 0.5;
        if ui.checkbox(&mut uq, "Ultra-Quiet").on_hover_text("Use 64-bit floating-point filter precision").changed() {
            values[peq::ULTRA_QUIET] = if uq { 1.0 } else { 0.0 };
        }

        ui.add_space(theme::metrics().space_16);
        ui.label(egui::RichText::new("Range:").color(pal.text_dim));
        let mut r96 = values[peq::RANGE_96] >= 0.5;
        if ui.radio(!r96, "30 dB").clicked() {
            r96 = false;
        }
        if ui.radio(r96, "96 dB").clicked() {
            r96 = true;
        }
        values[peq::RANGE_96] = if r96 { 1.0 } else { 0.0 };
    });
}

/// Draws the footer channel info and Power, Preview, Loop, Reset, Apply, and Close controls.
pub(super) fn draw_footer_row(
    ui: &mut egui::Ui,
    values: &mut [f64],
    state: &mut PeqUiState,
    preview_on: bool,
    reset_requested: &mut bool,
) -> Option<Answer> {
    let pal = theme::pal();
    let mut answer = None;
    ui.label(egui::RichText::new("In: L, R | Out: L, R").small().color(pal.text_dim));
    ui.add_space(theme::metrics().space_xs);
    ui.horizontal(|ui| {
        let power_on = values[peq::POWER] >= 0.5;
        let pwr_fill = if power_on { pal.ok } else { pal.button_off };
        let pwr_fg = if power_on { pal.white } else { pal.text_dim };
        if ui
            .add_sized([28.0, 22.0], egui::Button::new(egui::RichText::new("I/O").small().color(pwr_fg)).fill(pwr_fill))
            .on_hover_text("Toggle effect power (bypass)")
            .clicked()
        {
            values[peq::POWER] = if power_on { 0.0 } else { 1.0 };
        }
        let play_fill = if preview_on { pal.accent } else { pal.button_off };
        let play_fg = if preview_on { pal.white } else { pal.text };
        if ui
            .add_sized(
                [28.0, 22.0],
                egui::Button::new(egui::RichText::new(if preview_on { "\u{25A0}" } else { "\u{25B6}" }).color(play_fg)).fill(play_fill),
            )
            .on_hover_text(if preview_on { "Stop live preview" } else { "Preview effect live" })
            .clicked()
        {
            answer = Some(Answer::TogglePreview);
        }
        let loop_fill = if state.loop_preview { pal.well } else { pal.button_off };
        let loop_fg = if state.loop_preview { pal.accent } else { pal.text_dim };
        if ui
            .add_sized([42.0, 22.0], egui::Button::new(egui::RichText::new("Loop").small().color(loop_fg)).fill(loop_fill))
            .on_hover_text("Loop live preview")
            .clicked()
        {
            state.loop_preview = !state.loop_preview;
        }
        if ui.button("Reset").clicked() {
            *reset_requested = true;
            state.active_preset = "(Default)".to_string();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let btn_size = vec2(theme::metrics().eq_button_width, theme::metrics().eq_button_height);
            if ui.add(egui::Button::new("Close").min_size(btn_size)).clicked() {
                answer = Some(Answer::Cancel);
            }
            if ui.add(egui::Button::new("Apply").min_size(btn_size)).clicked() {
                answer = Some(Answer::Ok);
            }
        });
    });
    answer
}
