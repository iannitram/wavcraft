//! Clip body, waveform, fade curve, volume line, border, and header painting.

use egui::{Rect, Stroke, StrokeKind, pos2, vec2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{Clip, ClipContent};

use crate::theme;

use super::super::state::MtView;
use super::lane::LaneClipCtx;
use super::peaks::draw_clip_waveform;

fn clip_tint(r: u8, g: u8, b: u8, muted: bool, dark_mix: f32) -> egui::Color32 {
    let scale = if muted { dark_mix * 0.55 } else { dark_mix };
    let mix = |v: u8| ((f32::from(v) * scale + 14.0).clamp(0.0, 255.0)) as u8;
    theme::rgb(mix(r), mix(g), mix(b))
}

impl MtView {
    /// Paint a single clip's body, title bar, waveform, fade curves, volume line, border, and labels.
    /// Returns the clip's title-bar rectangle for hit-testing.
    pub(super) fn paint_clip(&self, p: &egui::Painter, mt: &Multitrack, c: &Clip, cr: Rect, ctx: &LaneClipCtx<'_>) -> Rect {
        let id = ctx.id;
        let lane = ctx.lane;
        let fm = ctx.fm;
        let [r, g, b] = ctx.track_color;

        let [cr_r, cr_g, cr_b] = c.color.unwrap_or([r, g, b]);
        let clip_col = theme::rgb(cr_r, cr_g, cr_b);
        let clip_dim = ctx.mute || c.muted;
        let body_fill = clip_tint(cr_r, cr_g, cr_b, clip_dim, 0.24);
        p.rect_filled(cr, 1.0, body_fill);
        let title_h = 16.0_f32.min(cr.height() * 0.35);
        let title_bar = Rect::from_min_size(cr.left_top(), vec2(cr.width(), title_h));
        let title_fill = clip_tint(cr_r, cr_g, cr_b, clip_dim, 0.34);
        p.rect_filled(title_bar, 1.0, title_fill);
        let body_rect = Rect::from_min_max(pos2(cr.left() + 1.0, title_bar.bottom()), pos2(cr.right() - 1.0, cr.bottom() - 1.0));
        let body_vis = body_rect.intersect(lane);
        if let ClipContent::Audio { source, offset } = c.content
            && let Some(peaks) = self.peak_cache.get(&source)
        {
            let wave_col = if clip_dim { clip_col.gamma_multiply(0.45) } else { clip_col };
            if let Some(cycle) = mt.clip_loop_len(c.id).filter(|&cy| c.length > cy && cy > 0) {
                let mut seg_pos = 0i64;
                while seg_pos < c.length {
                    let seg_len = (c.length - seg_pos).min(cycle);
                    let sx0 = cr.left() + (seg_pos as f64 / fm.rate_hz) as f32 * fm.pps;
                    let sw = (seg_len as f64 / fm.rate_hz) as f32 * fm.pps;
                    let seg_rect = Rect::from_min_max(pos2(sx0, body_rect.top()), pos2(sx0 + sw, body_rect.bottom()));
                    if seg_rect.right() >= lane.left() && seg_rect.left() <= lane.right() {
                        draw_clip_waveform(&p.with_clip_rect(seg_rect.intersect(body_vis)), seg_rect, peaks, offset, seg_len, c.gain_db, wave_col);
                    }
                    if seg_pos > 0 {
                        p.line_segment([pos2(sx0, cr.top()), pos2(sx0, cr.bottom())], Stroke::new(1.0, theme::with_alpha(theme::pal().white, 130)));
                    }
                    seg_pos += cycle;
                }
            } else {
                draw_clip_waveform(&p.with_clip_rect(body_vis), body_rect, peaks, offset, c.length, c.gain_db, wave_col);
            }
        }
        // Visual fade-in and fade-out curves on clip edges.
        let body_p = p.with_clip_rect(body_vis);
        if c.fade_in.len > 0 {
            let fw = ((c.fade_in.len as f64 / fm.rate_hz) as f32 * fm.pps).min(body_rect.width());
            if fw >= 2.0 {
                let pts = vec![
                    pos2(body_rect.left(), body_rect.top()),
                    pos2(body_rect.left() + fw, body_rect.top()),
                    pos2(body_rect.left(), body_rect.bottom()),
                ];
                body_p.add(egui::Shape::convex_polygon(pts, theme::with_alpha(theme::pal().black, 110), Stroke::NONE));
                body_p.line_segment(
                    [pos2(body_rect.left(), body_rect.bottom()), pos2(body_rect.left() + fw, body_rect.top())],
                    Stroke::new(1.0, theme::with_alpha(theme::pal().white, 170)),
                );
            }
        }
        if c.fade_out.len > 0 {
            let fw = ((c.fade_out.len as f64 / fm.rate_hz) as f32 * fm.pps).min(body_rect.width());
            if fw >= 2.0 {
                let pts = vec![
                    pos2(body_rect.right() - fw, body_rect.top()),
                    pos2(body_rect.right(), body_rect.top()),
                    pos2(body_rect.right(), body_rect.bottom()),
                ];
                body_p.add(egui::Shape::convex_polygon(pts, theme::with_alpha(theme::pal().black, 110), Stroke::NONE));
                body_p.line_segment(
                    [pos2(body_rect.right() - fw, body_rect.top()), pos2(body_rect.right(), body_rect.bottom())],
                    Stroke::new(1.0, theme::with_alpha(theme::pal().white, 170)),
                );
            }
        }
        // Thin yellow clip-volume envelope line across the clip body.
        if body_rect.height() > 14.0 {
            let vol_frac = (1.0 - ((c.gain_db.clamp(-36.0, 12.0) + 36.0) / 48.0)).clamp(0.08, 0.92);
            let vol_y = body_rect.top() + body_rect.height() * vol_frac;
            p.line_segment(
                [pos2(body_rect.left(), vol_y), pos2(body_rect.right(), vol_y)],
                Stroke::new(1.0, theme::with_alpha(theme::pal().caution, 175)),
            );
        }
        let picked = self.sel_clip == Some((id, c.id)) || self.sel_clips.contains(&c.id);
        p.rect_stroke(
            cr,
            1.0,
            Stroke::new(if picked { 1.5 } else { 1.0 }, if picked { theme::pal().white } else { clip_tint(cr_r, cr_g, cr_b, clip_dim, 0.5) }),
            StrokeKind::Inside,
        );
        let mut header_text = match mt.clip_type(c.id) {
            Some(ty) => format!("[{}] {}", ty.label(), c.name),
            None => c.name.clone(),
        };
        if c.loop_id.is_some() {
            header_text = format!("[Loop] {header_text}");
        }
        if (c.stretch - 1.0).abs() > 1e-4 {
            header_text = format!("[{:.0}%] {header_text}", c.stretch * 100.0);
        }
        if c.muted {
            header_text = format!("[Muted] {header_text}");
        } else if c.time_locked {
            header_text = format!("[Locked] {header_text}");
        }
        p.with_clip_rect(title_bar.intersect(lane)).text(
            title_bar.left_center() + vec2(theme::metrics().space_s, 0.0),
            egui::Align2::LEFT_CENTER,
            header_text,
            egui::FontId::proportional(theme::metrics().text_10),
            theme::pal().text_strong,
        );
        if cr.width() > 64.0 {
            p.with_clip_rect(title_bar.intersect(lane)).text(
                title_bar.right_center() - vec2(theme::metrics().space_s, 0.0),
                egui::Align2::RIGHT_CENTER,
                "Pan",
                egui::FontId::proportional(theme::metrics().text_9_5),
                theme::pal().text_dim,
            );
        }
        if c.gain_db.abs() > 0.05 && cr.width() > 44.0 {
            p.with_clip_rect(body_vis).text(
                pos2(body_rect.left() + 4.0, body_rect.bottom() - 2.0),
                egui::Align2::LEFT_BOTTOM,
                format!("{:+.1} dB", c.gain_db),
                egui::FontId::monospace(theme::metrics().text_9),
                theme::pal().white,
            );
        }

        title_bar
    }
}
