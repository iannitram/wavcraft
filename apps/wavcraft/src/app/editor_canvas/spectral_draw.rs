//! Spectral display texture rendering, frequency ruler, and marquee/lasso overlays.

use crate::app::*;

impl WaveApp {
    /// Draw the spectrogram textures and frequency ruler strip.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn editor_draw_spectrum(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        ec: &EditorCtx,
        area: Rect,
        start: f64,
        end: f64,
        ppp: f32,
    ) {
        let Some(doc) = &self.doc else { return };
        let cols = (area.width() * display::sane_scale(ppp) * 0.5).round().clamp(1.0, 2048.0);
        let rows = (area.height() * display::sane_scale(ppp) / ec.channels as f32).round().clamp(1.0, 768.0) as usize;
        let columns = Columns::covering(start, end, self.view.frames_per_px * f64::from(area.width() / cols), &self.params);
        self.renderer.ask(Job { generation: self.generation, columns, rows, params: self.params }, &doc.state);
        if let Some(picture) = self.renderer.take()
            && picture.job.generation == self.generation
            && picture.job.params == self.params
        {
            let texture = |(ch, image)| ui.ctx().load_texture(format!("spectrum-{ch}"), image, TextureOptions::LINEAR);
            self.spectrum = Some(SpectrumCache { job: picture.job, textures: picture.images.into_iter().enumerate().map(texture).collect() });
            self.edit_picture.picture(self.generation);
        }
        if let Some(cache) = &self.spectrum {
            let (left, right) = (area.left() + self.view.x_of(cache.job.columns.start), area.left() + self.view.x_of(cache.job.columns.end));
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            let (shown, drawn) = (self.freq_axis(), FreqAxis::from_params(&cache.job.params).clamped(ec.rate));
            for (ch, texture) in cache.textures.iter().enumerate() {
                let l = lane(area, ch, ec.channels).shrink2(vec2(0.0, theme::metrics().line_width));
                let y_of = |hz: f32| l.bottom() - shown.fraction_of_hz(hz) * l.height();
                let (top, bottom) = (y_of(drawn.max_hz), y_of(drawn.min_hz));
                if shown.scale() == drawn.scale() && top.is_finite() && bottom.is_finite() && bottom > top {
                    painter.with_clip_rect(l).image(texture.id(), Rect::from_min_max(pos2(left, top), pos2(right, bottom)), uv, theme::pal().white);
                }
            }
        }
        if let Some(strip) = ec.freq_ruler {
            let axis = self.freq_axis();
            for ch in 0..ec.channels {
                let l = lane(strip, ch, ec.channels).shrink2(vec2(0.0, theme::metrics().line_width));
                spectral::draw_freq_ruler(painter, l, &axis);
            }
        }
    }

    /// Draw the active marquee band box and lasso outline over the spectral display.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn editor_draw_spectral_overlays(&self, painter: &egui::Painter, ec: &EditorCtx, spectrum_area: Option<Rect>) {
        if let (Some(spectral), Some(area)) = (self.spectral(), spectrum_area) {
            let (x0, x1) =
                (ec.rect.left() + self.view.x_of(spectral.time.start() as f64), ec.rect.left() + self.view.x_of(spectral.time.end() as f64));
            let axis = self.freq_axis();
            for ch in 0..ec.channels {
                let l = lane(area, ch, ec.channels).shrink2(vec2(0.0, theme::metrics().line_width));
                let y = |hz: f32| {
                    let f = axis.fraction_of_hz(hz);
                    l.bottom() - if f.is_finite() { f.clamp(0.0, 1.0) } else { 0.0 } * l.height()
                };
                let r = Rect::from_min_max(pos2(x0, y(spectral.band.hi_hz)), pos2(x1, y(spectral.band.lo_hz)));
                let clipped = painter.with_clip_rect(l.intersect(ec.rect));
                clipped.rect_filled(r, 0.0, theme::pal().band_fill);
                clipped.rect_stroke(r, 0.0, Stroke::new(1.0, theme::pal().band_outline), egui::StrokeKind::Inside);
            }
        }
        let lasso_pts: Option<(&[(usize, f32)], bool)> = if let Some(drag) = self.lasso_drag.as_ref() {
            Some((&drag.points, false))
        } else {
            self.live_lasso().map(|l| (l.points.as_slice(), true))
        };
        if let (Some((pts, closed)), Some(area)) = (lasso_pts, spectrum_area)
            && pts.len() >= 2
        {
            let axis = self.freq_axis();
            for ch in 0..ec.channels {
                let l = lane(area, ch, ec.channels).shrink2(vec2(0.0, theme::metrics().line_width));
                let to_pos = |&(frame, hz): &(usize, f32)| -> Pos2 {
                    let x = ec.rect.left() + self.view.x_of(frame as f64);
                    let f = axis.fraction_of_hz(hz);
                    let y = l.bottom() - if f.is_finite() { f.clamp(0.0, 1.0) } else { 0.0 } * l.height();
                    pos2(x, y)
                };
                let screen_pts: Vec<Pos2> = pts.iter().map(to_pos).collect();
                let clipped = painter.with_clip_rect(l.intersect(ec.rect));
                let stroke = Stroke::new(theme::metrics().line_width, theme::pal().band_outline);
                if closed && screen_pts.len() >= 3 {
                    clipped.add(egui::Shape::closed_line(screen_pts, stroke));
                } else {
                    clipped.add(egui::Shape::line(screen_pts, stroke));
                }
            }
        }
    }
}
