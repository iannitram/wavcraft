//! Selection veil, cursor/playhead drawing, and post-paint editor panel actions.

use crate::app::*;

impl WaveApp {
    /// Draw the selection overlay, cursor line, and moving playhead marker.
    pub(in crate::app) fn editor_draw_selection_playhead(
        &self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        ec: &EditorCtx,
        wave_area: Option<Rect>,
        spectrum_area: Option<Rect>,
    ) {
        if !self.selection.is_empty() {
            let (a, b) =
                (ec.rect.left() + self.view.x_of(self.selection.start() as f64), ec.rect.left() + self.view.x_of(self.selection.end() as f64));
            let (x0, x1) = (a.max(ec.rect.left()), b.min(ec.rect.right()));
            let enabled = self.editor.as_ref().map_or(wavcraft_core::ChannelMask::ALL, |e| e.channels.within(ec.channels));
            let audition_look = self.settings.colors.selection.is_none();
            let veil = if audition_look { theme::selection_veil() } else { ec.selection_colour };
            if wave_area.is_none() && spectrum_area.is_none() {
                painter.rect_filled(Rect::from_min_max(pos2(x0, ec.body.top()), pos2(x1, ec.body.bottom())), 0.0, ec.selection_colour);
            }
            let areas: Vec<Rect> = [wave_area.filter(|_| !audition_look), spectrum_area].into_iter().flatten().collect();
            for area in areas {
                for ch in (0..ec.channels).filter(|&c| enabled.contains(c)) {
                    let l = lane(area, ch, ec.channels);
                    painter.rect_filled(Rect::from_min_max(pos2(x0, l.top()), pos2(x1, l.bottom())), 0.0, veil);
                }
            }
        }
        let x_cur = ec.rect.left() + self.view.x_of(self.selection.start() as f64);
        if x_cur >= ec.rect.left() && x_cur <= ec.rect.right() {
            painter.line_segment([pos2(x_cur, ec.rect.top()), pos2(x_cur, ec.rect.bottom())], Stroke::new(1.0, ec.cursor_colour));
        }
        let head = if self.previewing {
            None
        } else if self.playhead_live() {
            Some(self.player.position())
        } else {
            self.head_scrub.pos
        };
        if let Some(at) = head {
            let x = ec.rect.left() + self.view.x_of(at as f64);
            if x >= ec.rect.left() && x <= ec.rect.right() {
                painter.line_segment([pos2(x, ec.ruler_rect.top()), pos2(x, ec.rect.bottom())], Stroke::new(2.0, ec.playhead_colour));
                let top = ec.ruler_rect.top();
                painter.add(egui::Shape::convex_polygon(
                    vec![pos2(x - 6.0, top), pos2(x + 6.0, top), pos2(x, top + 10.0)],
                    ec.playhead_colour,
                    Stroke::NONE,
                ));
                let galley = painter.layout_no_wrap(self.fmt_time(at), egui::FontId::monospace(theme::metrics().text_small), ec.playhead_colour);
                let label_at = pos2((x + 9.0).min(ec.rect.right() - galley.size().x - 4.0), top + 1.0);
                painter.rect_filled(Rect::from_min_size(label_at, galley.size()).expand(2.0), 2.0, ec.ground);
                painter.galley(label_at, galley, ec.playhead_colour);
            }
        }
        if self.player.is_playing() && !self.previewing {
            ui.ctx().request_repaint();
        }
    }

    /// Apply transcript clicks, amplitude scale choice, channel toggles, and corner ≡ menus.
    pub(in crate::app) fn editor_finish_actions(
        &mut self,
        ui: &mut egui::Ui,
        wave_area: Option<Rect>,
        spectrum_area: Option<Rect>,
        transcript_click: Option<usize>,
        chosen_scale: Option<AmpScale>,
        toggled: Option<usize>,
    ) {
        if let Some(i) = transcript_click {
            self.transcript_click(i);
        }
        if let Some(scale) = chosen_scale {
            self.set_amp_scale(scale);
        }
        if let Some(ch) = toggled
            && let Err(why) = self.run_action(ActionId::ToggleChannel(ch as u8), ui.ctx())
        {
            self.error = Some(why);
        }
        let mut chosen = None;
        for (id, area) in [("waveform", wave_area), ("spectral", spectrum_area)] {
            if let Some(area) = area {
                let at = Rect::from_min_size(
                    pos2(area.right() - theme::metrics().panel_menu_button_width - theme::metrics().space_xs, area.top() + theme::metrics().space_xs),
                    vec2(theme::metrics().panel_menu_button_width, theme::metrics().panel_menu_button_height),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
                    if let Some(item) = panel_menu_button(ui, self.layout.maximized(&self.panels) == Some(id), id) {
                        chosen = Some((id, item));
                    }
                });
            }
        }
        if let Some((id, item)) = chosen
            && let Err(e) = self.run_panel_item(id, item)
        {
            self.notice = Some(e);
        }
    }
}
