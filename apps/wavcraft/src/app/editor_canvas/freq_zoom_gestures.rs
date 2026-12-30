//! Frequency ruler drags, pan/zoom gestures, and waveform fade-handle drags.

use crate::app::*;

impl WaveApp {
    /// Handle frequency-ruler pan/zoom drags and double-click reset, returning `(freq_busy, on_freq_click)`.
    pub(in crate::app) fn editor_freq_ruler_drag(&mut self, ui: &egui::Ui, response: &egui::Response, ec: &EditorCtx) -> (bool, bool) {
        if ec.over_freq_ruler(ui.input(|i| i.pointer.hover_pos()).unwrap_or(Pos2::ZERO)) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        if response.drag_started() {
            self.freq_drag = self.drag_origin.filter(|o| ec.over_freq_ruler(*o)).map(|origin| {
                let (anchor_t, lane_height) = ec.lane_at(origin.y);
                spectral::FreqDrag {
                    origin,
                    axis: self.freq_axis(),
                    zoom: response.dragged_by(egui::PointerButton::Secondary),
                    anchor_t,
                    lane_height,
                }
            });
        }
        let freq_busy = self.freq_drag.is_some();
        if let Some(drag) = self.freq_drag {
            if response.dragged()
                && let Some(pos) = response.interact_pointer_pos()
            {
                let dy = pos.y - drag.origin.y;
                let axis = if drag.zoom {
                    drag.axis.zoom_at((-dy * 0.01).exp(), drag.anchor_t, ec.rate)
                } else {
                    drag.axis.pan_by(dy / drag.lane_height, ec.rate)
                };
                spectral::set_axis(&mut self.params, &mut self.spectrum, axis, ec.rate);
            } else {
                self.freq_drag = None;
            }
        }
        let on_freq_click = (response.clicked() || response.double_clicked() || response.triple_clicked())
            && response.interact_pointer_pos().is_some_and(|p| ec.over_freq_ruler(p));
        if response.double_clicked() && on_freq_click {
            let full = FreqAxis::full_scale(self.freq_axis().scale(), ec.rate);
            spectral::set_axis(&mut self.params, &mut self.spectrum, full, ec.rate);
        }
        (freq_busy, on_freq_click)
    }

    /// Handle middle-button / Hand-tool panning and Zoom-tool / ruler right-drag range zooming.
    pub(in crate::app) fn editor_pan_zoom_gestures(&mut self, ui: &egui::Ui, response: &egui::Response, ec: &EditorCtx, freq_busy: bool) {
        let drag_dx = response.drag_delta().x;
        if !freq_busy
            && (response.dragged_by(egui::PointerButton::Middle) || (self.tool == Tool::Hand && response.dragged_by(egui::PointerButton::Primary)))
        {
            self.view.drag_by(drag_dx, ec.width, ec.frames);
        }
        let range_zoom = (response.drag_stopped_by(egui::PointerButton::Secondary) && self.drag_origin.is_some_and(|o| ec.ruler_rect.contains(o)))
            || (self.tool == Tool::Zoom && !freq_busy && response.drag_stopped_by(egui::PointerButton::Primary));
        if range_zoom
            && let (Some(origin), Some(end)) = (self.drag_origin, ui.input(|i| i.pointer.latest_pos()).or_else(|| response.interact_pointer_pos()))
        {
            let (a, b) = (self.view.frame_at(origin.x - ec.rect.left()), self.view.frame_at(end.x - ec.rect.left()));
            self.view.zoom_to_range(a, b, ec.width, ec.frames);
        }
        if self.tool == Tool::Zoom
            && response.clicked_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            let out = ui.input(|i| i.modifiers.alt);
            self.view.zoom_click(self.view.frame_at(pos.x - ec.rect.left()), out, ec.width, ec.frames);
        }
    }

    /// Handle waveform fade-in / fade-out corner handle hover and dragging.
    pub(in crate::app) fn editor_fade_handles(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        ec: &EditorCtx,
    ) -> Option<wavcraft_core::fade_handles::FadeGesture> {
        let mut fade_preview = None;
        if self.editor_shows("waveform") && self.tool.selects_time() && ec.frames > 0 {
            let origin = ec.body.min;
            let hit = |view: &Viewport, sel: &Selection, p: egui::Pos2| {
                wavcraft_core::fade_handles::handle_near(view, sel, ec.frames, p.x - origin.x, p.y - origin.y)
            };
            if self.fade_drag.is_none() {
                if let Some(pos) = ui.input(|i| i.pointer.hover_pos())
                    && hit(&self.view, &self.selection, pos).is_some()
                {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                if response.drag_started_by(egui::PointerButton::Primary)
                    && let Some(press) = ui.input(|i| i.pointer.press_origin())
                    && let Some(h) = hit(&self.view, &self.selection, press)
                {
                    self.fade_drag = Some(h);
                    self.fade_origin_y = press.y;
                }
            }
            if let Some(h) = self.fade_drag {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                if let Some(pos) = ui.input(|i| i.pointer.latest_pos()) {
                    let ctrl = ui.input(|i| i.modifiers.command);
                    let target = wavcraft_core::fade_handles::active_fade_range(&self.selection, ec.frames);
                    fade_preview = wavcraft_core::fade_handles::drag_fade(h, &self.view, target, pos.x - origin.x, pos.y - self.fade_origin_y, ctrl);
                }
                if response.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                    self.fade_drag = None;
                    if let Some(g) = fade_preview.take() {
                        let _ = self.run_fade(&g, ui.ctx());
                    }
                }
            }
        }
        fade_preview
    }
}
