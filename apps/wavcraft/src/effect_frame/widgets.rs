//! Shared layout widgets for effect dialogs: titled group box, row labels, and numeric value fields.

use std::ops::RangeInclusive;

use egui::{Stroke, Ui, vec2};

use super::VALUE_W;
use crate::theme;

/// A titled box, as Audition groups a dialog's controls ("Gain", "Pitch Transpose", ...).
pub fn group<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let pal = theme::pal();
    egui::Frame::new()
        .stroke(Stroke::new(1.0, pal.hairline))
        .inner_margin(egui::Margin::same(8))
        .corner_radius(2.0)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                if !title.is_empty() {
                    ui.label(egui::RichText::new(title).color(pal.text_dim));
                }
                add(ui)
            })
            .inner
        })
        .inner
}

/// A [`group`] as wide as the dialog, for a box that has its line to itself.
pub fn wide_group<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    group(ui, title, |ui| {
        ui.set_min_width(ui.available_width());
        add(ui)
    })
}

/// A row label in Audition's style: dim and right-aligned in `width`.
pub fn row_label(ui: &mut Ui, text: &str, width: f32) {
    let pal = theme::pal();
    ui.allocate_ui_with_layout(vec2(width, ui.spacing().interact_size.y), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.label(egui::RichText::new(text).color(pal.text_dim));
    });
}

/// The blue number Audition shows beside a control (it can be dragged or typed), and its unit.
pub fn value_field(ui: &mut Ui, value: &mut f64, range: RangeInclusive<f64>, unit: &str, decimals: usize) -> egui::Response {
    let pal = theme::pal();
    let span = (range.end() - range.start()).abs();
    let r = ui
        .scope(|ui| {
            ui.visuals_mut().override_text_color = Some(pal.timecode);
            ui.visuals_mut().widgets.inactive.bg_fill = pal.background;
            ui.visuals_mut().widgets.inactive.weak_bg_fill = pal.background;
            ui.add_sized(
                vec2(VALUE_W, ui.spacing().interact_size.y),
                egui::DragValue::new(value).range(range).speed(span / 400.0).max_decimals(decimals).min_decimals(0),
            )
        })
        .inner;
    if !unit.is_empty() {
        ui.label(egui::RichText::new(unit).color(pal.text_dim));
    }
    r
}
