//! Waveform lane painting, amplitude ruler, fade handles, and transcript strip.

use crate::app::*;

impl WaveApp {
    /// Draw the waveform lanes, amplitude ruler, channel toggles, fade handles, and transcript strip.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn editor_draw_waveform(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        ec: &EditorCtx,
        area: Rect,
        start: f64,
        end: f64,
        ppp: f32,
        hair: f32,
        fade_preview: Option<&wavcraft_core::fade_handles::FadeGesture>,
    ) -> (Option<usize>, Option<usize>) {
        let mut toggled = None;
        let mut transcript_click = None;
        let lane_h = theme::metrics().control_height;
        let transcript_strip = (area.height() > lane_h * 2.0 && self.editor.as_ref().and_then(|e| e.history.current().transcript()).is_some())
            .then(|| Rect::from_min_max(pos2(area.left(), area.bottom() - lane_h), area.max));
        let wave_rect = transcript_strip.map_or(area, |strip| Rect::from_min_max(area.min, pos2(area.right(), strip.top())));
        let cols = display::physical_columns(wave_rect.width(), ppp);
        let [r, g, b] = self.settings.colors.waveform.unwrap_or_else(|| self.settings.waveform_rgb());
        let wave = theme::rgb(r, g, b);
        let editing = self.editor.as_ref().map_or(wavcraft_core::ChannelMask::ALL, |e| e.channels.within(ec.channels));
        let layered = self.settings.channel_layout == ChannelLayout::Layered && ec.channels > 1;
        let lanes = if layered { 1 } else { ec.channels };
        let mask = self.editor.as_ref().and_then(|e| e.history.current().source().channel_mask);
        let fallback = wavcraft_core::channels::labels(mask, ec.channels);
        let sel_x = (!self.selection.is_empty() && self.settings.colors.selection.is_none())
            .then(|| (ec.rect.left() + self.view.x_of(self.selection.start() as f64), ec.rect.left() + self.view.x_of(self.selection.end() as f64)));
        let sel_ground = theme::selection_ground(self.dark);
        let uniform_wave = !layered && matches!(self.settings.theme, settings::Theme::Charcoal | settings::Theme::Classic);
        let zoom = self.amp_zoom.get();
        let hud_scale =
            if self.hud.drag_start_db.is_some() && self.hud.gain_db.abs() > 1e-3 { 10f32.powf(self.hud.gain_db as f32 / 20.0) } else { 1.0 };
        let has_sel = !self.selection.is_empty();
        for lane_index in 0..lanes {
            let l = lane(wave_rect, lane_index, lanes);
            let (first, last) = if layered { (0, ec.channels) } else { (lane_index, lane_index + 1) };
            let lane_sel = sel_x.filter(|_| (first..last).any(|ch| editing.contains(ch)));
            if let Some((a, b)) = lane_sel {
                let (x0, x1) = (a.max(l.left()), b.min(l.right()));
                if x1 > x0 {
                    painter.rect_filled(Rect::from_min_max(pos2(x0, l.top()), pos2(x1, l.bottom())), 0.0, sel_ground);
                }
            }
            let mid = l.center().y;
            painter.line_segment([pos2(l.left(), mid), pos2(l.right(), mid)], Stroke::new(hair, theme::pal().hairline));
            let chip_to_paint = if !layered { self.editor_lane_chip(ui, painter, ec, l, lane_index, editing, &fallback) } else { None };
            let half = l.height() * 0.5 - 2.0;
            if let Some(doc) = self.doc.as_ref() {
                for ch in first..last {
                    let [br, bg, bb] =
                        if ec.channels > 1 && !uniform_wave { theme::wave_on(ec.ground, channel_color(ch)) } else { [wave.r(), wave.g(), wave.b()] };
                    let lit = editing.covers_all(ec.channels) || editing.contains(ch);
                    let wave_color = match (lit, layered) {
                        (true, true) => theme::rgba(br, bg, bb, 190),
                        (true, false) => theme::rgb(br, bg, bb),
                        (false, _) => theme::rgba(br, bg, bb, 70),
                    };
                    let on_ground = if lit { theme::rgb(br / 4 + 8, bg / 4 + 8, bb / 4 + 8) } else { theme::rgba(br / 4, bg / 4, bb / 4, 110) };
                    for (i, (lo, hi)) in doc.waveform_columns(ch, start, end, cols).into_iter().enumerate() {
                        let x = display::column_x(l.left(), i, ppp);
                        let in_sel = lane_sel.is_some_and(|(a, b)| x >= a && x <= b);
                        let amp = if lit && (!has_sel || in_sel) { zoom * hud_scale } else { zoom };
                        let (top, bottom) = (mid - (hi * amp).clamp(-1.0, 1.0) * half, mid - (lo * amp).clamp(-1.0, 1.0) * half);
                        painter.line_segment(
                            [pos2(x, top.min(bottom - hair)), pos2(x, bottom)],
                            Stroke::new(hair, if in_sel { on_ground } else { wave_color }),
                        );
                    }
                }
            }
            if let Some((chip, lit, label)) = chip_to_paint {
                painter.rect_filled(chip, 2.0, theme::with_alpha(theme::pal().black, if lit { 170 } else { 90 }));
                painter.text(
                    chip.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::monospace(theme::metrics().text_10),
                    if lit { theme::pal().white } else { theme::pal().text_faint },
                );
            }
            let ruler_lane = Rect::from_min_max(pos2(ec.amp_col.left(), l.top()), pos2(ec.amp_col.right(), l.bottom()));
            draw_amp_ruler(painter, ruler_lane, self.settings.amp_scale, self.amp_zoom);
            if let Some(ch) = self.editor_channel_buttons(ui, painter, ec, ruler_lane, first, last, editing, uniform_wave, wave) {
                toggled = Some(ch);
            }
        }
        if ec.frames > 0 {
            let range = wavcraft_core::fade_handles::active_fade_range(&self.selection, ec.frames);
            draw_fade_handles(painter, wave_rect, &self.view, range, self.fade_drag, fade_preview);
        }
        if let Some(strip) = transcript_strip {
            self.transcript_lane_width = strip.width().max(1.0).round() as u32;
            transcript_click = self
                .editor
                .as_ref()
                .and_then(|e| e.history.current().transcript())
                .and_then(|t| draw_transcript_lane(ui, painter, strip, &self.view, &t.words, self.transcript_lane_width));
        }
        (toggled, transcript_click)
    }
}
