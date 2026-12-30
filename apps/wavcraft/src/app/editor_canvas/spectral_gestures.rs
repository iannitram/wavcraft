//! Marquee and Lasso spectral drags, Escape clearing, and right-click edge extension.

use crate::app::*;

impl WaveApp {
    /// Handle Marquee and Lasso spectral drags, plus Escape clearing and right-click edge extension.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn editor_marquee_lasso_escape(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        ec: &EditorCtx,
        marquee_hit: Option<Rect>,
        marquee_starts: bool,
        lasso_hit: Option<Rect>,
        lasso_starts: bool,
    ) {
        let axis = self.freq_axis();
        let nyquist = ec.rate as f32 / 2.0;
        let (time_fmt, snap_frames) = (self.time_format, self.snap_frames);
        let frame_at = |view: &Viewport, pos: Pos2| ec.frame_at(view, pos, time_fmt, snap_frames);
        if let Some(area) = marquee_hit {
            let lane_of =
                |pos: Pos2| (((pos.y - area.top()) / (area.height() / ec.channels as f32).max(1.0)).floor().max(0.0) as usize).min(ec.channels - 1);
            let hz_at = |pos: Pos2, ch: usize| {
                let l = lane(area, ch, ec.channels).shrink2(vec2(0.0, theme::metrics().line_width));
                axis.hz_at_fraction((1.0 - (pos.y - l.top()) / l.height().max(1.0)).clamp(0.0, 1.0))
            };
            if marquee_starts && let Some(origin) = ui.input(|i| i.pointer.press_origin()) {
                let (ch, frame0) = (lane_of(origin), frame_at(&self.view, origin));
                let hz0 = hz_at(origin, ch);
                let inside =
                    self.spectral().filter(|s| (s.time.start()..=s.time.end()).contains(&frame0) && (s.band.lo_hz..=s.band.hi_hz).contains(&hz0));
                self.marquee = Some(match inside {
                    Some(from) => MarqueeDrag::Move { from, frame0, hz0, ch },
                    None => MarqueeDrag::Draw { frame0, hz0, ch },
                });
            }
            if let Some(drag) = self.marquee {
                if response.dragged_by(egui::PointerButton::Primary)
                    && let Some(pos) = response.interact_pointer_pos()
                {
                    let frame = frame_at(&self.view, pos);
                    match drag {
                        MarqueeDrag::Draw { frame0, hz0, ch } => {
                            let hz = hz_at(pos, ch);
                            self.selection = Selection { anchor: frame0, head: frame };
                            self.set_band(Some(Band { feather_hz: self.feather_hz, feather_ms: self.feather_ms, ..Band::new(hz0, hz, nyquist) }));
                        }
                        MarqueeDrag::Move { from, frame0, hz0, ch } => {
                            let moved = from.moved(frame as i64 - frame0 as i64, hz_at(pos, ch) - hz0, ec.frames, nyquist);
                            self.selection = moved.time;
                            self.set_band(Some(moved.band));
                        }
                    }
                }
                if response.drag_stopped() {
                    self.marquee = None;
                }
            }
        }
        if let Some(area) = lasso_hit {
            let lane_of =
                |pos: Pos2| (((pos.y - area.top()) / (area.height() / ec.channels as f32).max(1.0)).floor().max(0.0) as usize).min(ec.channels - 1);
            let hz_at = |pos: Pos2, ch: usize| {
                let l = lane(area, ch, ec.channels).shrink2(vec2(0.0, theme::metrics().line_width));
                axis.hz_at_fraction((1.0 - (pos.y - l.top()) / l.height().max(1.0)).clamp(0.0, 1.0))
            };
            if lasso_starts && let Some(origin) = ui.input(|i| i.pointer.press_origin()) {
                let (ch, frame0) = (lane_of(origin), frame_at(&self.view, origin));
                self.band = None;
                self.lasso_drag = Some(LassoDrag { ch, points: vec![(frame0, hz_at(origin, ch))] });
            }
            if let Some(drag) = self.lasso_drag.as_mut() {
                if response.dragged_by(egui::PointerButton::Primary)
                    && let Some(pos) = response.interact_pointer_pos()
                {
                    let pt = (frame_at(&self.view, pos), hz_at(pos, drag.ch));
                    if drag.points.last().is_none_or(|&(f, h)| f != pt.0 || (h - pt.1).abs() > 0.5) {
                        drag.points.push(pt);
                    }
                }
                if response.drag_stopped()
                    && let Some(done) = self.lasso_drag.take()
                {
                    let lasso = LassoSelection::new(&done.points, nyquist, self.feather_hz, self.feather_ms, ec.rate);
                    if let Some(extent) = lasso.time_range() {
                        self.selection = extent;
                        self.set_lasso(Some(lasso));
                    } else {
                        self.set_lasso(None);
                    }
                }
            }
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) && !ui.ctx().text_edit_focused() {
            self.set_band(None);
            self.set_lasso(None);
            self.marquee = None;
            self.lasso_drag = None;
        }
        let ctrl = ui.input(|i| i.modifiers.command);
        if response.secondary_clicked() && ctrl && !self.settings.right_click_menu {
            self.ctrl_context_menu = true;
        }
        if self.ctrl_context_menu && !response.secondary_clicked() && !egui::Popup::is_any_open(ui.ctx()) {
            self.ctrl_context_menu = false;
        }
        if self.tool.selects_time()
            && !ctrl
            && response.secondary_clicked()
            && let Some(pos) = response.interact_pointer_pos()
            && !ec.ruler_rect.contains(pos)
        {
            self.right_click_at(frame_at(&self.view, pos), ec.frames);
        }
    }
}
