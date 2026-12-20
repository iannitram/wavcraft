//! Single-track row layout, header/lane painting, clip rendering, and automation lane dispatch.

use egui::{Rect, Sense, Stroke, pos2, vec2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{BusId, ChannelFormat, Route, TrackId, TrackKind};

use crate::theme;

use super::super::automation::automation_row;
use super::super::clips::LaneClipCtx;
use super::super::header::TrackHeaderInfo;
use super::super::menu;
use super::super::state::{FrameActions, FrameMetrics, MAX_ROW_H, MIN_ROW_H, MtView, header_w, row_h};

/// Shared per-frame timeline context passed to each track row, lane input handler, and overlay pass.
pub(super) struct RowDrawCtx<'a> {
    pub(super) fm: &'a FrameMetrics,
    pub(super) buses: &'a [(BusId, String)],
    pub(super) tick_xs: &'a [f32],
    pub(super) ruler_left: f32,
    pub(super) ph_x: f32,
    pub(super) razor_hover_sample: Option<i64>,
    pub(super) drop_hover: Option<egui::Pos2>,
    pub(super) menu_state: &'a menu::MenuState,
}

impl RowDrawCtx<'_> {
    pub(super) fn sample_x(&self, samples: i64) -> f32 {
        self.ruler_left + (samples as f64 / self.fm.rate_hz) as f32 * self.fm.pps - self.fm.scroll_x
    }
}

/// Allocated screen-space geometry for a single track row and its timeline lane.
#[derive(Clone, Copy)]
pub(super) struct TrackRowGeom {
    pub(super) row: Rect,
    pub(super) lane: Rect,
    pub(super) row_h: f32,
}

impl MtView {
    /// Draw a single track or bus row: pinned header, interactive timeline lane, clips, overlays,
    /// and optional automation lane beneath it.
    pub(super) fn draw_track_row(&mut self, ui: &mut egui::Ui, mt: &mut Multitrack, id: TrackId, ctx: &RowDrawCtx<'_>, actions: &mut FrameActions) {
        let Some(t) = mt.session.track(id) else { return };
        let is_bus = t.kind == TrackKind::Aux;
        let cur_out = t.mixer.output.clone();
        let cur_in_bus = match t.mixer.input {
            Route::Bus(b) => Some(b),
            _ => None,
        };
        let (name, chans, mut clips, [r, g, b]) = (t.name.clone(), t.channels(), t.clips().to_vec(), t.color);
        // Sort clips ascending by z-order so frontmost clip paints last (on top) and wins hits.
        clips.sort_by_key(|c| (mt.clip_z(c.id), c.start, c.id.0));
        let fmt_label = match t.format {
            ChannelFormat::Mono => "M",
            ChannelFormat::Stereo => "St",
            ChannelFormat::Surround51 => "5.1",
            _ => t.format.label(),
        };
        let (orig_mute, orig_solo, orig_vol, orig_mon) = (t.mixer.mute, t.mixer.solo, t.mixer.volume_db, t.mixer.input_monitor);
        let orig_pan = if t.mixer.pan.len() >= 2 { (t.mixer.pan[0] + t.mixer.pan[1]) * 0.5 } else { t.mixer.pan.first().copied().unwrap_or(0.0) };
        let orig_arm = t.mixer.record_arm;
        let row_h = self.track_heights.get(&id).copied().unwrap_or(row_h()).clamp(MIN_ROW_H, MAX_ROW_H);
        let (row, _) = ui.allocate_exact_size(vec2(ctx.fm.avail_w, row_h), Sense::hover());
        let header = Rect::from_min_size(row.min, vec2(header_w() - theme::metrics().space_xs, row_h));
        let lane = Rect::from_min_size(pos2(row.left() + header_w(), row.top()), vec2(ctx.fm.avail_lane_w, row_h));
        if !is_bus {
            self.last_rows.push((id, row, lane));
        }
        let selected = self.selected == Some(id);
        let p = ui.painter();
        p.rect_filled(header, 0.0, if selected { theme::pal().track_header_selected } else { theme::pal().track_header });
        p.rect_filled(lane, 0.0, theme::pal().track_lane);
        p.line_segment([pos2(row.left(), row.bottom()), pos2(row.right(), row.bottom())], Stroke::new(1.0, theme::pal().well));
        p.line_segment([pos2(header.right(), row.top()), pos2(header.right(), row.bottom())], Stroke::new(2.0, theme::pal().well));
        let colour = theme::rgb(r, g, b);
        p.rect_filled(Rect::from_min_size(header.min, vec2(theme::metrics().space_s, row_h)), 0.0, colour);

        let hdr_info = TrackHeaderInfo {
            id,
            is_bus,
            cur_out,
            cur_in_bus,
            name,
            chans,
            fmt_label,
            clip_count: clips.len(),
            orig_mute,
            orig_solo,
            orig_vol,
            orig_mon,
            orig_pan,
            orig_arm,
            row_h,
            header,
        };
        let mute = self.draw_track_header(ui, mt, &hdr_info, ctx.buses, actions);

        self.handle_lane_input(ui, mt, id, lane, ctx, actions);

        let p = ui.painter_at(lane);
        for &tx in ctx.tick_xs {
            p.line_segment([pos2(tx, lane.top()), pos2(tx, lane.bottom())], Stroke::new(1.0, theme::pal().hairline));
        }

        let clip_ctx = LaneClipCtx {
            id,
            lane,
            row_h,
            track_color: [r, g, b],
            mute,
            razor_hover_sample: ctx.razor_hover_sample,
            menu_state: ctx.menu_state,
            fm: ctx.fm,
        };
        self.draw_lane_clips(ui, &p, mt, &clips, &clip_ctx, actions);

        let geom = TrackRowGeom { row, lane, row_h };
        self.paint_lane_overlays(&p, mt, id, geom, ctx);

        if self.lanes.contains_key(&id) {
            automation_row(
                ui,
                mt,
                id,
                ctx.fm.avail_w,
                ctx.fm.avail_lane_w,
                ctx.fm.scroll_x,
                ctx.fm.pps,
                &mut self.lanes,
                &mut self.dragging,
                &mut self.undo,
                &mut self.redo,
                &mut self.undo_gen,
                self.session_gen,
                &mut actions.failure,
            );
        }
    }
}
