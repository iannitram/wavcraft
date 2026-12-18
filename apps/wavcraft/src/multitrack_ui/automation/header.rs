//! Pinned automation lane header controls (parameter selector and Thin button).

use std::collections::HashMap;

use egui::{Rect, vec2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{AutoParam, TrackId};

use crate::theme;

use super::super::state::note;
use super::UndoCtx;

/// Draw the pinned left header for an automation lane.
///
/// Returns `true` if the user switched the lane parameter (updating `lanes`), so the caller can
/// skip drawing the old parameter's curve for this frame.
pub(super) fn draw_header(
    ui: &mut egui::Ui,
    header: Rect,
    mt: &mut Multitrack,
    id: TrackId,
    param: &AutoParam,
    lanes: &mut HashMap<TrackId, AutoParam>,
    ctx: &mut UndoCtx<'_>,
) -> bool {
    let mut h = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(header.shrink2(vec2(theme::metrics().space_m, theme::metrics().space_3)))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let mut choice = param.clone();
    h.horizontal(|ui| {
        ui.weak("Lane");
        egui::ComboBox::from_id_salt(("auto-param", id.0)).selected_text(param.label()).width(70.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut choice, AutoParam::Volume, "volume");
            ui.selectable_value(&mut choice, AutoParam::Pan(0), "pan");
        });
    });
    let n = mt.lane(id, param).map_or(0, |l| l.points.len());
    h.horizontal(|ui| {
        ui.weak(format!("{n} points"));
        if ui
            .add_enabled(n > 2, egui::Button::new("Thin").small())
            .on_hover_text("Remove points that change the curve by under a tolerance")
            .clicked()
        {
            ctx.push(mt);
            let tol = if *param == AutoParam::Volume { 0.25 } else { 0.01 };
            note(ctx.failure, mt.automation_thin(id, param, tol).map(|_| ()));
        }
    });
    h.weak("click: add · drag: move · right-click: delete");
    if choice != *param {
        lanes.insert(id, choice);
        return true;
    }
    false
}
