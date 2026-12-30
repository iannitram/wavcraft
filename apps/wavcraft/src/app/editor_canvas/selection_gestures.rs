//! Marker flag drags and Select-tool click, double/triple click, and edge-drag gestures.

use crate::app::*;

impl WaveApp {
    /// Handle dragging a marker flag along the ruler.
    pub(in crate::app) fn editor_marker_drag(&mut self, ui: &egui::Ui, response: &egui::Response, ec: &EditorCtx) {
        let marker_drag_button = [egui::PointerButton::Primary, egui::PointerButton::Secondary, egui::PointerButton::Middle]
            .into_iter()
            .find(|b| response.drag_started_by(*b));
        if marker_drag_button.is_some_and(|b| marker_drag_may_start(b, self.tool))
            && let Some(e) = &self.editor
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
            && let markers = e.history.current().markers()
            && let Some(id) = self.markers_ui.handle_at(markers, &self.view, ec.ruler_rect, origin)
        {
            let grabbed = ec.frame_at(&self.view, origin, self.time_format, self.snap_frames) as u64;
            self.markers_ui.start_drag(markers, id, grabbed);
        }
        if self.markers_ui.drag.is_some() {
            if let Some(pos) = response.interact_pointer_pos() {
                self.markers_ui.drag_to(ec.frame_at(&self.view, pos, self.time_format, self.snap_frames) as u64);
            }
            if response.drag_stopped_by(egui::PointerButton::Primary)
                && let (Some(d), Some(e)) = (self.markers_ui.drag.take(), self.editor.as_mut())
                && e.move_marker(d.id, d.start)
                && let Some(i) = e.history.current().markers().index_of(d.id)
            {
                self.markers_ui.pick.click(e.history.current().markers(), i, false, false);
            }
        }
    }

    /// Handle Select-tool click, double/triple click, edge drag, and Shift-extend selection.
    pub(in crate::app) fn editor_select_gesture(&mut self, ui: &egui::Ui, response: &egui::Response, ec: &EditorCtx, shift: bool) {
        let fpp = self.view.frames_per_px;
        let frame_at = |view: &Viewport, pos: Pos2| ec.frame_at(view, pos, self.time_format, self.snap_frames);
        let snap =
            |app: &WaveApp, frame: usize, targets: &[u64]| app.editor.as_ref().map_or(frame, |e| app.snap_at(e, frame as u64, fpp, targets) as usize);
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            self.snap_targets = vec![self.selection.start() as u64, self.selection.end() as u64];
            if let Some(edge) = self.selection.edge_near(&self.view, origin.x - ec.rect.left(), GRAB_PX) {
                self.selection.grab(edge);
                self.selection.head = snap(self, frame_at(&self.view, pos), &self.snap_targets);
            } else if shift {
                self.selection.extend_to(snap(self, frame_at(&self.view, pos), &self.snap_targets));
            } else {
                let (anchor, head) =
                    (snap(self, frame_at(&self.view, origin), &self.snap_targets), snap(self, frame_at(&self.view, pos), &self.snap_targets));
                self.selection = Selection { anchor, head };
                if self.settings.context_channel_editing
                    && let Some(editor) = self.editor.as_mut()
                {
                    let channels = editor.history.current().channel_count();
                    let top = ec.rect.top() + theme::metrics().ruler_height;
                    let y = (origin.y - top) / (ec.rect.bottom() - top).max(1.0);
                    editor.channels = view::mask_after_drag(y, channels, true, editor.channels);
                }
            }
        } else if response.dragged_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.selection.head = snap(self, frame_at(&self.view, pos), &self.snap_targets);
        } else if response.triple_clicked_by(egui::PointerButton::Primary) {
            self.selection = Selection::all(ec.frames);
        } else if response.double_clicked_by(egui::PointerButton::Primary) {
            self.selection = Selection::visible(&self.view, ec.width, ec.frames);
        } else if response.clicked_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.head_scrub.pos = None;
            let targets = [self.selection.start() as u64, self.selection.end() as u64];
            let at = snap(self, frame_at(&self.view, pos), &targets);
            if shift {
                self.selection.extend_to(at);
            } else {
                self.selection = Selection::at(at);
            }
        }
    }
}
