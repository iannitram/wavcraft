//! Track automation lane rendering and point editing (f109).

mod header;
mod interact;
mod paint;

use std::collections::HashMap;

use egui::{Pos2, Rect, Sense, pos2, vec2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{AutoParam, TrackId};

use crate::theme;

use super::menu::{self, MtSnapshot};
use super::state::{header_w, row_h};

/// The range a lane is drawn over (volume shows -60 to +12 dB; the model's floor is lower).
fn display_range(p: &AutoParam) -> (f32, f32) {
    match p {
        AutoParam::Volume => (-60.0, 12.0),
        _ => (-1.0, 1.0),
    }
}

/// Shared undo/failure handles threaded through automation lane header and pointer edits.
struct EditCtx<'a> {
    undo: &'a mut Vec<MtSnapshot>,
    redo: &'a mut Vec<MtSnapshot>,
    undo_gen: &'a mut u64,
    session_gen: u64,
    failure: &'a mut Option<String>,
}

impl EditCtx<'_> {
    fn push_undo(&mut self, mt: &Multitrack) {
        menu::push_undo(self.undo, self.redo, self.undo_gen, self.session_gen, mt);
    }
}

/// Coordinate mapping between `(seconds, value)` and screen positions inside an automation lane.
struct LaneCoords {
    lane: Rect,
    scroll_x: f32,
    px_per_sec: f32,
    lo: f32,
    hi: f32,
}

impl LaneCoords {
    fn new(lane: Rect, scroll_x: f32, px_per_sec: f32, param: &AutoParam) -> Self {
        let (lo, hi) = display_range(param);
        Self { lane, scroll_x, px_per_sec, lo, hi }
    }

    fn to_pos(&self, t: f64, v: f32) -> Pos2 {
        pos2(
            self.lane.left() + t as f32 * self.px_per_sec - self.scroll_x,
            self.lane.bottom() - 4.0 - ((v.clamp(self.lo, self.hi) - self.lo) / (self.hi - self.lo)) * (row_h() - 8.0),
        )
    }

    fn from_pos(&self, p: Pos2) -> (f64, f32) {
        let t = f64::from(((p.x - self.lane.left() + self.scroll_x) / self.px_per_sec).max(0.0));
        let v = self.lo + ((self.lane.bottom() - 4.0 - p.y) / (row_h() - 8.0)).clamp(0.0, 1.0) * (self.hi - self.lo);
        (t, v)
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
    let mut ctx = EditCtx { undo, redo, undo_gen, session_gen, failure };
    if header::draw_header(ui, header, mt, id, &param, lanes, &mut ctx) {
        return;
    }
    let coords = LaneCoords::new(lane, scroll_x, px_per_sec, &param);
    let rate = f64::from(mt.rate());
    let pts: Vec<Pos2> =
        mt.lane(id, &param).map(|l| l.points.iter().map(|p| coords.to_pos(p.at as f64 / rate, p.value)).collect()).unwrap_or_default();
    interact::handle_lane_input(ui, mt, id, &param, &coords, &pts, dragging, &mut ctx);
    paint::paint_lane(ui, &param, &coords, &pts);
}
