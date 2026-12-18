//! Pointer interaction for adding, dragging, and deleting automation lane points.

use egui::{Pos2, Sense};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{AutoParam, TrackId};

use super::super::state::note;
use super::{EditCtx, LaneCoords};

/// Handles click-to-add, drag-to-move, and right-click-to-delete on an automation lane.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_lane_input(
    ui: &mut egui::Ui,
    mt: &mut Multitrack,
    id: TrackId,
    param: &AutoParam,
    coords: &LaneCoords,
    pts: &[Pos2],
    dragging: &mut Option<(TrackId, AutoParam, usize)>,
    ctx: &mut EditCtx<'_>,
) {
    let resp = ui.interact(coords.lane, ui.id().with(("auto", id.0)), Sense::click_and_drag());
    let near = |at: Pos2| pts.iter().position(|q| q.distance(at) <= 8.0);
    if let Some(at) = resp.interact_pointer_pos() {
        if resp.drag_started() {
            *dragging = near(at).map(|i| (id, param.clone(), i));
            if dragging.is_some() {
                ctx.push_undo(mt);
            }
        }
        if resp.dragged()
            && let Some((tid, tp, i)) = dragging.clone().filter(|(t, p, _)| *t == id && p == param)
        {
            let (t, v) = coords.from_pos(at);
            match mt.automation_move(tid, &tp, i, t, v) {
                Ok(ni) => *dragging = Some((tid, tp, ni)),
                Err(e) => *ctx.failure = Some(e.to_string()),
            }
        }
        if resp.clicked() && near(at).is_none() {
            ctx.push_undo(mt);
            let (t, v) = coords.from_pos(at);
            note(ctx.failure, mt.automation_add(id, param, t, v).map(|_| ()));
        }
        if resp.secondary_clicked()
            && let Some(i) = near(at)
        {
            ctx.push_undo(mt);
            note(ctx.failure, mt.automation_delete(id, param, i));
        }
    }
    if resp.drag_stopped() {
        *dragging = None;
    }
}
