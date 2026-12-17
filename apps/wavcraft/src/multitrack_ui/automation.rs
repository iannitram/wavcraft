//! Track automation lane rendering and point editing (f109).

use std::collections::HashMap;

use egui::{Rect, Sense, Stroke, pos2, vec2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{AutoParam, TrackId};

use crate::theme;

use super::menu::{self, MtSnapshot};
use super::state::{header_w, note, row_h};

/// The range a lane is drawn over (volume shows -60 to +12 dB; the model's floor is lower).
fn display_range(p: &AutoParam) -> (f32, f32) {
    match p {
        AutoParam::Volume => (-60.0, 12.0),
        _ => (-1.0, 1.0),
    }
}

/// The automation lane row under a track (f109): pinned header on the left and horizontally
/// scrolled lane on the right. Click empty lane to add a point, drag a point to move it,
/// right-click a point to delete it, Thin removes redundant points.
#[allow(clippy::too_many_arguments)]
pub(super) fn automation_row(
    ui: &mut egui::Ui,
    mt: &mut Multitrack,
    id: TrackId,
    avail_w: f32,
    avail_lane_w: f32,
    scroll_x: f32,
    px_per_sec: f32,
    lanes: &mut HashMap<TrackId, AutoParam>,
    dragging: &mut Option<(TrackId, AutoParam, usize)>,
    undo: &mut Vec<MtSnapshot>,
    redo: &mut Vec<MtSnapshot>,
    undo_gen: &mut u64,
    session_gen: u64,
    failure: &mut Option<String>,
) {
    let Some(param) = lanes.get(&id).cloned() else { return };
    let (row, _) = ui.allocate_exact_size(vec2(avail_w, row_h()), Sense::hover());
    let header = Rect::from_min_size(row.min, vec2(header_w() - theme::metrics().space_s, row_h()));
    let lane = Rect::from_min_size(pos2(row.left() + header_w(), row.top()), vec2(avail_lane_w, row_h()));
    ui.painter().rect_filled(header, 3.0, theme::pal().track_header);
    ui.painter().rect_filled(lane, 0.0, theme::pal().track_lane);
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
    let n = mt.lane(id, &param).map_or(0, |l| l.points.len());
    h.horizontal(|ui| {
        ui.weak(format!("{n} points"));
        if ui
            .add_enabled(n > 2, egui::Button::new("Thin").small())
            .on_hover_text("Remove points that change the curve by under a tolerance")
            .clicked()
        {
            menu::push_undo(undo, redo, undo_gen, session_gen, mt);
            let tol = if param == AutoParam::Volume { 0.25 } else { 0.01 };
            note(failure, mt.automation_thin(id, &param, tol).map(|_| ()));
        }
    });
    h.weak("click: add · drag: move · right-click: delete");
    if choice != param {
        lanes.insert(id, choice);
        return;
    }
    let (lo, hi) = display_range(&param);
    let rate = f64::from(mt.rate());
    let to_pos = |t: f64, v: f32| {
        pos2(lane.left() + t as f32 * px_per_sec - scroll_x, lane.bottom() - 4.0 - ((v.clamp(lo, hi) - lo) / (hi - lo)) * (row_h() - 8.0))
    };
    let from_pos = |p: egui::Pos2| {
        let t = f64::from(((p.x - lane.left() + scroll_x) / px_per_sec).max(0.0));
        let v = lo + ((lane.bottom() - 4.0 - p.y) / (row_h() - 8.0)).clamp(0.0, 1.0) * (hi - lo);
        (t, v)
    };
    let pts: Vec<egui::Pos2> =
        mt.lane(id, &param).map(|l| l.points.iter().map(|p| to_pos(p.at as f64 / rate, p.value)).collect()).unwrap_or_default();
    let resp = ui.interact(lane, ui.id().with(("auto", id.0)), Sense::click_and_drag());
    let near = |at: egui::Pos2| pts.iter().position(|q| q.distance(at) <= 8.0);
    if let Some(at) = resp.interact_pointer_pos() {
        if resp.drag_started() {
            *dragging = near(at).map(|i| (id, param.clone(), i));
            if dragging.is_some() {
                menu::push_undo(undo, redo, undo_gen, session_gen, mt);
            }
        }
        if resp.dragged()
            && let Some((tid, tp, i)) = dragging.clone().filter(|(t, p, _)| *t == id && *p == param)
        {
            let (t, v) = from_pos(at);
            match mt.automation_move(tid, &tp, i, t, v) {
                Ok(ni) => *dragging = Some((tid, tp, ni)),
                Err(e) => *failure = Some(e.to_string()),
            }
        }
        if resp.clicked() && near(at).is_none() {
            menu::push_undo(undo, redo, undo_gen, session_gen, mt);
            let (t, v) = from_pos(at);
            note(failure, mt.automation_add(id, &param, t, v).map(|_| ()));
        }
        if resp.secondary_clicked()
            && let Some(i) = near(at)
        {
            menu::push_undo(undo, redo, undo_gen, session_gen, mt);
            note(failure, mt.automation_delete(id, &param, i));
        }
    }
    if resp.drag_stopped() {
        *dragging = None;
    }
    let p = ui.painter_at(lane);
    let (zero_v, zero_label) = if param == AutoParam::Volume { (0.0, "0 dB") } else { (0.0, "centre") };
    let zy = to_pos(0.0, zero_v).y;
    p.line_segment([pos2(lane.left(), zy), pos2(lane.right(), zy)], Stroke::new(1.0, theme::pal().hairline));
    p.text(
        pos2(lane.left() + 3.0, zy - 1.0),
        egui::Align2::LEFT_BOTTOM,
        zero_label,
        egui::FontId::monospace(theme::metrics().text_9),
        theme::pal().text_faint,
    );
    let line = theme::pal().marker;
    if let (Some(first), Some(last)) = (pts.first(), pts.last()) {
        let mut path = vec![pos2(lane.left(), first.y)];
        path.extend(pts.iter().copied());
        path.push(pos2(lane.right(), last.y));
        p.add(egui::Shape::line(path, Stroke::new(1.5, line)));
    }
    for q in &pts {
        if q.x >= lane.left() - 6.0 && q.x <= lane.right() + 6.0 {
            p.circle_filled(*q, 4.0, line);
            p.circle_stroke(*q, 4.0, Stroke::new(1.0, theme::pal().black));
        }
    }
}
