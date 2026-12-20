//! Footer bar for effect dialogs: In/Out channel readout, Power, Preview, Loop, Apply, and Close.

use egui::{Sense, Stroke, Ui, pos2, vec2};

use super::{FrameState, VALUE_W};
use crate::effect_dialog::Answer;
use crate::theme;

/// The footer: In/Out channels, then Power, Preview and Loop on the left and Apply and Close on
/// the right. `preview` is whether this dialog offers a live preview.
pub fn footer(ui: &mut Ui, state: &mut FrameState, io_channels: usize, preview: bool, preview_on: bool) -> Option<Answer> {
    let pal = theme::pal();
    let mut answer = None;
    let names = match io_channels {
        1 => "1",
        6 => "L, R, C, LFE, Ls, Rs",
        _ => "L, R",
    };
    ui.separator();
    ui.label(egui::RichText::new(format!("In: {names} | Out: {names}")).small().color(pal.text_dim));
    ui.horizontal(|ui| {
        if preview {
            if power_button(ui, state.power).on_hover_text("Toggle the power state of the effect").clicked() {
                state.power = !state.power;
            }
            let (fill, fg) = if preview_on { (pal.accent, pal.white) } else { (pal.button_off, pal.text) };
            let tip = if preview_on { "Stop Preview" } else { "Preview Play" };
            if ui
                .add(egui::Button::new(egui::RichText::new(if preview_on { "\u{25A0}" } else { "\u{25B6}" }).color(fg)).fill(fill))
                .on_hover_text(tip)
                .clicked()
            {
                answer = Some(Answer::TogglePreview);
            }
            ui.add_enabled(false, egui::Button::new(egui::RichText::new("\u{1F501}").color(pal.accent)))
                .on_disabled_hover_text("Toggle Loop: the preview always loops the selection");
        }
        let btn_w = VALUE_W + theme::metrics().space_l;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(egui::Button::new("Close").min_size(vec2(btn_w, 0.0))).clicked() {
                answer = Some(Answer::Cancel);
            }
            if ui.add(egui::Button::new("Apply").min_size(vec2(btn_w, 0.0))).clicked() {
                answer = Some(Answer::Ok);
            }
        });
    });
    answer
}

/// Audition's power button: a green square with the power symbol when on, grey when off.
fn power_button(ui: &mut Ui, on: bool) -> egui::Response {
    let pal = theme::pal();
    let side = ui.spacing().interact_size.y;
    let (rect, resp) = ui.allocate_exact_size(vec2(side, side), Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, if on { pal.ok } else { pal.button_off });
    let fg = if on { pal.white } else { pal.text_dim };
    let c = rect.center();
    let r = side * 0.28;
    // The ring, open at the top, and the bar through the gap.
    let points: Vec<egui::Pos2> = (0..=24)
        .map(|k| {
            let a = (-60.0_f32 + 300.0 * k as f32 / 24.0).to_radians() - std::f32::consts::FRAC_PI_2;
            pos2(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(1.5, fg)));
    painter.line_segment([pos2(c.x, c.y - r - 1.5), pos2(c.x, c.y)], Stroke::new(1.5, fg));
    resp
}
