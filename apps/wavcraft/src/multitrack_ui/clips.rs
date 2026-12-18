//! Clip waveform peak cache, clip rendering, edge trimming, marquee selection, and clip drag/tool handlers.

use egui::{Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{Clip, ClipContent, ClipId, SourceId, TrackId, TrackKind};

use crate::theme;

use super::menu;
use super::ruler::{collect_snap_targets, snap_sample};
use super::state::{ClipDrag, FrameActions, FrameMetrics, MtTool, MtView, PEAK_BINS_PER_SEC, RightClipDrag, RightDropMenu, SlipDrag, note};

fn clip_tint(r: u8, g: u8, b: u8, muted: bool, dark_mix: f32) -> egui::Color32 {
    let scale = if muted { dark_mix * 0.55 } else { dark_mix };
    let mix = |v: u8| ((f32::from(v) * scale + 14.0).clamp(0.0, 255.0)) as u8;
    theme::rgb(mix(r), mix(g), mix(b))
}

fn brighten_wave(c: egui::Color32) -> egui::Color32 {
    let lift = |v: u8| ((f32::from(v) * 1.25 + 32.0).clamp(0.0, 255.0)) as u8;
    theme::rgb(lift(c.r()), lift(c.g()), lift(c.b()))
}

/// Cached min/max amplitude peaks per channel for one loaded clip source, for fast clip waveform drawing.
pub(super) struct SourcePeaks {
    pub(super) channels: usize,
    pub(super) frames: usize,
    pub(super) sample_rate: u32,
    pub(super) bins_per_sec: f32,
    pub(super) peaks: Vec<Vec<(f32, f32)>>,
}

impl SourcePeaks {
    fn build(buf: &wavcraft_core::multitrack::ModelBuffer) -> SourcePeaks {
        let channels = buf.channels.len();
        let frames = buf.frames();
        let rate = buf.sample_rate.max(1);
        let frames_per_bin = ((rate as f32 / PEAK_BINS_PER_SEC).round() as usize).max(1);
        let bin_count = frames.div_ceil(frames_per_bin);
        let mut peaks = Vec::with_capacity(channels);
        for ch in &buf.channels {
            let mut row = Vec::with_capacity(bin_count);
            for chunk in ch.chunks(frames_per_bin) {
                let (mut lo, mut hi) = (0.0f32, 0.0f32);
                for &s in chunk {
                    lo = lo.min(s);
                    hi = hi.max(s);
                }
                row.push((lo, hi));
            }
            peaks.push(row);
        }
        SourcePeaks { channels, frames, sample_rate: rate, bins_per_sec: rate as f32 / frames_per_bin as f32, peaks }
    }
}

/// The linear amplitude scale for a clip's gain in dB. A non-finite gain falls back to unity so a
/// corrupt or truncated value cannot turn the waveform geometry into NaN.
fn clip_gain_scale(gain_db: f32) -> f32 {
    if !gain_db.is_finite() {
        return 1.0;
    }
    10.0f32.powf(gain_db / 20.0).clamp(0.0, 8.0)
}

/// Draw one clip's waveform. Returns early when the body is too small, the clip has no peaks, or
/// the clip length is not positive.
fn draw_clip_waveform(
    p: &egui::Painter,
    body: Rect,
    peaks: &SourcePeaks,
    offset_samples: i64,
    length_samples: i64,
    gain_db: f32,
    colour: egui::Color32,
) {
    if body.width() < 2.0 || body.height() < 6.0 || peaks.peaks.is_empty() || length_samples <= 0 {
        return;
    }
    let ch_count = peaks.peaks.len().min(2);
    let lane_h = body.height() / ch_count as f32;
    let gain = clip_gain_scale(gain_db);
    let rate = f64::from(peaks.sample_rate.max(1));
    let start_sec = (offset_samples.max(0) as f64) / rate;
    let dur_sec = (length_samples as f64) / rate;
    let cols = (body.width().ceil() as usize).clamp(1, 2400);
    let col_w = body.width() / cols as f32;
    let wave_col = brighten_wave(colour);
    let mid_col = theme::with_alpha(colour, 90);
    for (ci, row) in peaks.peaks.iter().take(ch_count).enumerate() {
        if row.is_empty() {
            continue;
        }
        let top = body.top() + ci as f32 * lane_h;
        let mid = top + lane_h * 0.5;
        let half = (lane_h * 0.5 - 1.5).max(1.0);
        p.line_segment([pos2(body.left(), mid), pos2(body.right(), mid)], Stroke::new(1.0, mid_col));
        for col in 0..cols {
            let t0 = start_sec + dur_sec * (col as f64 / cols as f64);
            let t1 = start_sec + dur_sec * ((col + 1) as f64 / cols as f64);
            let b0 = ((t0 * f64::from(peaks.bins_per_sec)).floor() as usize).min(row.len() - 1);
            let b1 = ((t1 * f64::from(peaks.bins_per_sec)).ceil() as usize).clamp(b0 + 1, row.len());
            let (mut lo, mut hi) = (0.0f32, 0.0f32);
            for &(a, b) in &row[b0..b1] {
                lo = lo.min(a);
                hi = hi.max(b);
            }
            let y_top = mid - (hi * gain).clamp(-1.0, 1.0) * half;
            let y_bot = mid - (lo * gain).clamp(-1.0, 1.0) * half;
            let x = body.left() + (col as f32 + 0.5) * col_w;
            if (y_bot - y_top).abs() < 0.75 {
                p.line_segment([pos2(x, mid - 0.5), pos2(x, mid + 0.5)], Stroke::new(col_w.max(1.0), wave_col));
            } else {
                p.line_segment([pos2(x, y_top), pos2(x, y_bot)], Stroke::new(col_w.max(1.0), wave_col));
            }
        }
    }
}

/// Per-lane context passed into [`MtView::draw_lane_clips`].
pub(super) struct LaneClipCtx<'a> {
    pub(super) id: TrackId,
    pub(super) lane: Rect,
    pub(super) row_h: f32,
    pub(super) track_color: [u8; 3],
    pub(super) mute: bool,
    pub(super) razor_hover_sample: Option<i64>,
    pub(super) menu_state: &'a menu::MenuState,
    pub(super) fm: &'a FrameMetrics,
}

impl MtView {
    pub(super) fn ensure_peaks(&mut self, source: SourceId) {
        let Some(mt) = &self.mt else { return };
        let Some(loaded) = mt.session.pool.get(source) else { return };
        let stale = self.peak_cache.get(&source).is_none_or(|p| p.frames != loaded.buffer.frames() || p.channels != loaded.buffer.channels.len());
        if stale {
            self.peak_cache.insert(source, SourcePeaks::build(&loaded.buffer));
        }
    }

    /// Paint every visible clip in a track lane and handle clip trim, click, drag, razor, slip,
    /// right-drag, double-click, and clip context menus.
    pub(super) fn draw_lane_clips(
        &mut self,
        ui: &mut egui::Ui,
        p: &egui::Painter,
        mt: &mut Multitrack,
        clips: &[Clip],
        ctx: &LaneClipCtx<'_>,
        actions: &mut FrameActions,
    ) {
        let id = ctx.id;
        let lane = ctx.lane;
        let fm = ctx.fm;
        let [r, g, b] = ctx.track_color;
        let sec_at = |x: f32| (f64::from(x - lane.left() + fm.scroll_x) / f64::from(fm.pps)).max(0.0);
        let time_tool = self.tool == MtTool::TimeSelection;

        let shown: Vec<bool> = clips.iter().map(|c| mt.clip_visible(c.id)).collect();
        for (ci, c) in clips.iter().enumerate().filter(|(ci, _)| shown.get(*ci).copied().unwrap_or(false)) {
            let x0 = lane.left() + (c.start as f64 / fm.rate_hz) as f32 * fm.pps - fm.scroll_x;
            let w = ((c.length as f64 / fm.rate_hz) as f32 * fm.pps).max(4.0);
            let cr = Rect::from_min_size(pos2(x0, lane.top() + theme::metrics().line_width), vec2(w, ctx.row_h - theme::metrics().space_xs));
            if cr.right() < lane.left() || cr.left() > lane.right() {
                continue;
            }
            let vis_cr = cr.intersect(lane);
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
                            draw_clip_waveform(
                                &p.with_clip_rect(seg_rect.intersect(body_vis)),
                                seg_rect,
                                peaks,
                                offset,
                                seg_len,
                                c.gain_db,
                                wave_col,
                            );
                        }
                        if seg_pos > 0 {
                            p.line_segment(
                                [pos2(sx0, cr.top()), pos2(sx0, cr.bottom())],
                                Stroke::new(1.0, theme::with_alpha(theme::pal().white, 130)),
                            );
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

            // Non-destructive clip edge trim handles (6 px on left & right edges, Move/TimeSelection only).
            let edge_w = 6.0_f32;
            let mut trimming = false;
            if matches!(self.tool, MtTool::Move | MtTool::TimeSelection) && !c.time_locked && cr.width() > 18.0 {
                let left_edge = Rect::from_min_max(cr.left_top(), pos2(cr.left() + edge_w, cr.bottom())).intersect(lane);
                let right_edge = Rect::from_min_max(pos2(cr.right() - edge_w, cr.top()), cr.right_bottom()).intersect(lane);
                if left_edge.width() > 1.0 {
                    let lresp = ui
                        .interact(left_edge, ui.id().with(("clip_trim_l", id.0, c.id.0)), Sense::drag())
                        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                    if lresp.drag_started()
                        && let Some(pos) = lresp.interact_pointer_pos()
                    {
                        menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                        self.clip_trim = Some((id, c.id, true, c.start, pos.x));
                    }
                    if lresp.dragged()
                        && let Some((tt, tc, is_start, orig_edge, start_x)) = self.clip_trim
                        && tt == id
                        && tc == c.id
                        && is_start
                        && let Some(pos) = lresp.interact_pointer_pos()
                    {
                        let delta_secs = f64::from(pos.x - start_x) / f64::from(fm.pps);
                        let raw = (orig_edge + (delta_secs * fm.rate_hz).round() as i64).max(0);
                        let target = if fm.snap_enabled {
                            let targets = collect_snap_targets(mt, &[c.id], fm.ph_samples);
                            let (s, hit) = snap_sample(raw, &targets, fm.pps, fm.rate_hz);
                            self.snap_guide = hit;
                            s
                        } else {
                            self.snap_guide = None;
                            raw
                        };
                        actions.trim_clip_to = Some((id, c.id, true, target));
                        trimming = true;
                    }
                    if lresp.drag_stopped() {
                        self.clip_trim = None;
                        self.snap_guide = None;
                        actions.trim_ended = true;
                    }
                }
                if right_edge.width() > 1.0 {
                    let rresp = ui
                        .interact(right_edge, ui.id().with(("clip_trim_r", id.0, c.id.0)), Sense::drag())
                        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                    if rresp.drag_started()
                        && let Some(pos) = rresp.interact_pointer_pos()
                    {
                        menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                        self.clip_trim = Some((id, c.id, false, c.end(), pos.x));
                    }
                    if rresp.dragged()
                        && let Some((tt, tc, is_start, orig_edge, start_x)) = self.clip_trim
                        && tt == id
                        && tc == c.id
                        && !is_start
                        && let Some(pos) = rresp.interact_pointer_pos()
                    {
                        let delta_secs = f64::from(pos.x - start_x) / f64::from(fm.pps);
                        let raw = (orig_edge + (delta_secs * fm.rate_hz).round() as i64).max(c.start + 1);
                        let target = if fm.snap_enabled {
                            let targets = collect_snap_targets(mt, &[c.id], fm.ph_samples);
                            let (s, hit) = snap_sample(raw, &targets, fm.pps, fm.rate_hz);
                            self.snap_guide = hit;
                            s
                        } else {
                            self.snap_guide = None;
                            raw
                        };
                        actions.trim_clip_to = Some((id, c.id, false, target));
                        trimming = true;
                    }
                    if rresp.drag_stopped() {
                        self.clip_trim = None;
                        self.snap_guide = None;
                        actions.trim_ended = true;
                    }
                }
            }

            // Tool-aware clip interaction (strictly clipped to `vis_cr`).
            if self.tool == MtTool::Marquee {
                // In Marquee mode, let the lane receive 2D marquee drags cleanly.
                continue;
            }
            let inner = if matches!(self.tool, MtTool::Move | MtTool::TimeSelection) && !c.time_locked && cr.width() > 18.0 {
                cr.shrink2(vec2(edge_w, 0.0)).intersect(lane)
            } else {
                vis_cr
            };
            if inner.width() < 1.0 {
                continue;
            }
            let title_move = Rect::from_min_max(pos2(inner.left(), title_bar.top()), pos2(inner.right(), title_bar.bottom())).intersect(lane);
            let body_area = Rect::from_min_max(pos2(inner.left(), title_bar.bottom()), pos2(inner.right(), cr.bottom())).intersect(lane);
            let hover = match self.tool {
                MtTool::Razor => "click to split clip (Shift+click splits all tracks)",
                MtTool::Slip => "drag horizontally to slip audio inside clip boundaries",
                MtTool::TimeSelection => "drag title bar to move, drag body to select time, drag edges to trim",
                _ => "drag to move (Alt+drag to copy, right-drag for options), drag edges to trim, double-click for Waveform",
            };
            let move_rect = if time_tool { title_move } else { inner };
            let mut move_resp =
                ui.interact(move_rect, ui.id().with(("clip", c.id.0)), Sense::click_and_drag()).on_hover_text(format!("{} ({hover})", c.name));
            if self.tool == MtTool::Razor {
                move_resp = move_resp.on_hover_cursor(egui::CursorIcon::Crosshair);
            } else if self.tool == MtTool::Slip {
                move_resp = move_resp.on_hover_cursor(egui::CursorIcon::Grab);
            }
            let cresp = if time_tool && body_area.width() > 1.0 && body_area.height() > 1.0 {
                move_resp.union(ui.interact(body_area, ui.id().with(("clip-body", c.id.0)), Sense::click()))
            } else {
                move_resp
            };

            if self.tool == MtTool::Razor {
                if cresp.clicked()
                    && let Some(pp) = cresp.interact_pointer_pos()
                {
                    let raw = (sec_at(pp.x) * fm.rate_hz).round() as i64;
                    let at = ctx.razor_hover_sample.unwrap_or(raw);
                    let all_tracks = ui.input(|i| i.modifiers.shift);
                    actions.razor_split = Some((id, c.id, at, all_tracks));
                }
                continue;
            }

            if cresp.clicked() {
                self.selected = Some(id);
                self.sel_clip = Some((id, c.id));
                if time_tool && let Some(pp) = cresp.interact_pointer_pos() {
                    let sec = sec_at(pp.x);
                    let _ = (mt.set_playhead(sec), mt.set_selection(sec, sec));
                }
                let add = ui.input(|i| i.modifiers.shift || i.modifiers.command);
                match self.sel_clips.iter().position(|x| *x == c.id) {
                    Some(pos) if add => {
                        self.sel_clips.remove(pos);
                    }
                    None if add => self.sel_clips.push(c.id),
                    _ => self.sel_clips = vec![c.id],
                }
            }

            // Right-button press on a clip: track potential right-drag (Move/Copy/Copy Unique).
            let sec_pressed_here =
                ui.input(|i| i.pointer.secondary_pressed()) && ui.input(|i| i.pointer.hover_pos()).is_some_and(|hp| move_rect.contains(hp));
            if sec_pressed_here && self.right_drag.is_none() {
                self.selected = Some(id);
                self.sel_clip = Some((id, c.id));
                if !self.sel_clips.contains(&c.id) {
                    self.sel_clips = vec![c.id];
                }
                if let Some(press) = ui.input(|i| i.pointer.hover_pos()) {
                    let group = |cid: ClipId| if self.suspend_groups { vec![cid] } else { mt.group_members(cid) };
                    let mut ids_drag: Vec<ClipId> = self.sel_clips.iter().flat_map(|x| group(*x)).collect();
                    ids_drag.extend(group(c.id));
                    ids_drag.sort_by_key(|x| x.0);
                    ids_drag.dedup();
                    self.right_drag = Some(RightClipDrag {
                        track: id,
                        clips: ids_drag,
                        press,
                        cur: press,
                        active: false,
                        focus_start: c.start,
                        focus_len: c.length,
                        target_track: id,
                        target_delta: 0,
                    });
                }
            }

            if !trimming
                && cresp.drag_started()
                && ui.input(|i| i.pointer.primary_down())
                && let Some(press) = ui.input(|i| i.pointer.press_origin()).or_else(|| cresp.interact_pointer_pos())
            {
                self.selected = Some(id);
                self.sel_clip = Some((id, c.id));
                if !self.sel_clips.contains(&c.id) {
                    self.sel_clips = vec![c.id];
                }
                if self.tool == MtTool::Slip {
                    actions.slip_begin = Some((c.id, press.x));
                } else {
                    let alt_copy = ui.input(|i| i.modifiers.alt);
                    actions.drag_begin = Some((c.id, id, press, alt_copy));
                }
            }
            if cresp.double_clicked() && self.tool == MtTool::Move {
                self.edit_request = Some((id, ci + 1));
            }

            // Context menu opens on regular right-click (suppressed when a right-drag happened).
            if self.right_drop_menu.is_none() && self.right_drag.as_ref().is_none_or(|rd| !rd.active) {
                let facts = menu::facts(c, mt.session.edit.playhead, mt.session.edit.selection);
                cresp.context_menu(|ui| {
                    if let Some(cmd) = menu::clip_menu(ui, ctx.menu_state, &facts) {
                        actions.pending = Some(cmd);
                    }
                });
            }
        }
    }

    /// Paint 2D Marquee drag box over the viewport while active, and commit selection on release.
    pub(super) fn handle_marquee_drag(&mut self, ui: &egui::Ui, mt: &mut Multitrack, ruler_lane: Rect, fm: &FrameMetrics) {
        let Some(mut md) = self.marquee_drag.clone() else { return };
        let (down, pos) = ui.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
        if let Some(pt) = pos {
            md.cur = pt;
        }
        let box_rect = Rect::from_two_pos(md.origin, md.cur);
        ui.painter().rect_filled(box_rect, 0.0, theme::pal().accent_fill);
        ui.painter().rect_stroke(box_rect, 0.0, Stroke::new(1.5, theme::pal().accent), StrokeKind::Inside);
        if down {
            self.marquee_drag = Some(md);
        } else {
            // Commit 2D marquee selection: set time selection + pick all intersecting clips.
            let t0 = f64::from(((box_rect.left() - ruler_lane.left() + self.scroll_x) / fm.pps).max(0.0));
            let t1 = f64::from(((box_rect.right() - ruler_lane.left() + self.scroll_x) / fm.pps).max(0.0));
            let (s0, s1) = ((t0.min(t1) * fm.rate_hz).round() as i64, (t0.max(t1) * fm.rate_hz).round() as i64);
            let _ = mt.set_selection(t0.min(t1), t0.max(t1));
            let mut picked = Vec::new();
            for &(tid, row, _) in &self.last_rows {
                if row.bottom() < box_rect.top() || row.top() > box_rect.bottom() {
                    continue;
                }
                if let Some(tr) = mt.session.track(tid) {
                    for c in tr.clips() {
                        if mt.clip_visible(c.id) && c.start < s1 && c.end() > s0 {
                            picked.push(c.id);
                        }
                    }
                }
            }
            self.sel_clip = picked.first().and_then(|cid| Some((mt.clip_track(*cid)?, *cid)));
            self.sel_clips = picked;
            self.marquee_drag = None;
        }
    }

    /// Apply post-lane clip interactions: Razor split, Slip drag, Move/Alt+drag copy, right-drag +
    /// drop popup, and clip edge trim.
    pub(super) fn handle_clip_interactions(
        &mut self,
        ui: &egui::Ui,
        ctx: &egui::Context,
        mt: &mut Multitrack,
        fm: &FrameMetrics,
        actions: &mut FrameActions,
    ) {
        // Handle Razor click split.
        if let Some((tid, cid, at, all_tracks)) = actions.razor_split {
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            if all_tracks {
                mt.split_all_at(at);
            } else {
                note(&mut actions.failure, mt.split_clip(tid, cid, at).map(|_| ()));
            }
            if self.undo.last().is_some_and(|s| s.matches(mt)) {
                self.undo.pop();
            }
        }

        // Handle Slip tool drag (Y).
        if let Some((cid, press_x)) = actions.slip_begin
            && let Some(c) = mt.clip(cid)
            && let ClipContent::Audio { source, offset } = c.content
        {
            let src_frames = mt.session.pool.get(source).map_or(0, |a| a.frames() as i64);
            let max_off = (src_frames - c.length).max(0);
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            self.slip_drag = Some(SlipDrag { clip: cid, press_x, orig_offset: offset, max_offset: max_off });
        }
        if let Some(sd) = self.slip_drag.clone() {
            let (down, pos) = ui.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
            if let Some(pt) = pos {
                let delta_samples = (f64::from(pt.x - sd.press_x) / f64::from(fm.pps) * fm.rate_hz).round() as i64;
                // Dragging right reveals earlier audio (decreases source offset), matching DAW Slip conventions.
                let next_off = (sd.orig_offset - delta_samples).clamp(0, sd.max_offset);
                if let Some(cm) = mt.session.find_clip_mut(sd.clip)
                    && let ClipContent::Audio { offset, .. } = &mut cm.content
                {
                    *offset = next_off;
                }
            }
            if !down {
                self.slip_drag = None;
                if self.undo.last().is_some_and(|s| s.matches(mt)) {
                    self.undo.pop();
                }
            }
        }

        // Handle Move / Alt+drag copy.
        if let Some((mut clip, track, press, alt_copy)) = actions.drag_begin {
            let group = |c: ClipId| if self.suspend_groups { vec![c] } else { mt.group_members(c) };
            let mut ids: Vec<ClipId> = self.sel_clips.iter().flat_map(|c| group(*c)).collect();
            ids.extend(group(clip));
            ids.sort_by_key(|c| c.0);
            ids.dedup();
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            if alt_copy {
                let earliest = ids.iter().filter_map(|c| mt.clip(*c)).map(|c| c.start).min().unwrap_or(0);
                let top_track = mt.session.tracks.iter().find(|t| t.clips().iter().any(|c| ids.contains(&c.id))).map_or(track, |t| t.id);
                if let Ok(made) = mt.duplicate_clips_to(&ids, top_track, earliest, false)
                    && !made.is_empty()
                {
                    ids = made.clone();
                    clip = made[0];
                    self.sel_clips = made;
                    if let Some(t) = mt.clip_track(clip) {
                        self.sel_clip = Some((t, clip));
                    }
                }
            }
            let focus_start = mt.clip(clip).map_or(0, |c| c.start);
            let focus_len = mt.clip(clip).map_or(0, |c| c.length);
            let moving = ids.into_iter().filter_map(|c| Some((c, mt.clip_track(c)?, mt.clip(c)?.start))).collect();
            self.clip_drag = Some(ClipDrag { clip, track, press, focus_start, focus_len, moving });
        }
        if let Some(d) = self.clip_drag.clone() {
            let (down, pos) = ui.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
            if let Some(p) = pos {
                let raw_delta = (f64::from(p.x - d.press.x) / f64::from(fm.pps) * fm.rate_hz).round() as i64;
                let moving_ids: Vec<ClipId> = d.moving.iter().map(|(c, _, _)| *c).collect();
                let delta = if fm.snap_enabled {
                    let targets = collect_snap_targets(mt, &moving_ids, fm.ph_samples);
                    let cand_start = (d.focus_start + raw_delta).max(0);
                    let cand_end = cand_start + d.focus_len;
                    let (s_snapped, s_hit) = snap_sample(cand_start, &targets, fm.pps, fm.rate_hz);
                    let (e_snapped, e_hit) = snap_sample(cand_end, &targets, fm.pps, fm.rate_hz);
                    match (s_hit, e_hit) {
                        (Some(sh), Some(eh)) => {
                            if (cand_start - sh).abs() <= (cand_end - eh).abs() {
                                self.snap_guide = Some(sh);
                                s_snapped - d.focus_start
                            } else {
                                self.snap_guide = Some(eh);
                                (e_snapped - d.focus_len).max(0) - d.focus_start
                            }
                        }
                        (Some(sh), None) => {
                            self.snap_guide = Some(sh);
                            s_snapped - d.focus_start
                        }
                        (None, Some(eh)) => {
                            self.snap_guide = Some(eh);
                            (e_snapped - d.focus_len).max(0) - d.focus_start
                        }
                        (None, None) => {
                            self.snap_guide = None;
                            raw_delta
                        }
                    }
                } else {
                    self.snap_guide = None;
                    raw_delta
                };
                let kind = mt.session.track(d.track).map_or(TrackKind::Audio, |t| t.kind);
                let order = mt.clip_tracks(kind);
                let rows: Vec<&(TrackId, Rect, Rect)> = self.last_rows.iter().filter(|(t, _, _)| order.contains(t)).collect();
                let under = rows.iter().find(|(_, r, _)| p.y < r.bottom()).or(rows.last()).map(|(t, _, _)| *t);
                let at = |t: TrackId| order.iter().position(|x| *x == t);
                let shift = match (under.and_then(at), at(d.track)) {
                    (Some(to), Some(from)) => to as isize - from as isize,
                    _ => 0,
                };
                let idx: Vec<isize> = d.moving.iter().filter_map(|(_, t, _)| at(*t)).map(|i| i as isize).collect();
                let (lo, hi) = (idx.iter().copied().min().unwrap_or(0), idx.iter().copied().max().unwrap_or(0));
                let shift = shift.max(-lo).min((order.len() as isize - 1 - hi).max(-lo));
                for (c, t, start) in &d.moving {
                    let to = at(*t).and_then(|i| order.get((i as isize + shift) as usize)).copied().unwrap_or(*t);
                    note(&mut actions.failure, mt.move_clip(*c, to, (start + delta).max(0)));
                }
                if let Some(t) = mt.clip_track(d.clip) {
                    self.selected = Some(t);
                    self.sel_clip = Some((t, d.clip));
                }
            }
            if !down {
                self.clip_drag = None;
                self.snap_guide = None;
                if self.undo.last().is_some_and(|s| s.matches(mt)) {
                    self.undo.pop();
                }
            }
        }

        // Handle right-button drag on a clip -> ghost preview + drop popup (Move / Copy / Copy Unique).
        if let Some(mut rd) = self.right_drag.clone() {
            let (down, pos) = ui.input(|i| (i.pointer.secondary_down(), i.pointer.interact_pos().or_else(|| i.pointer.hover_pos())));
            if let Some(p) = pos {
                rd.cur = p;
                if !rd.active && p.distance(rd.press) > 5.0 {
                    rd.active = true;
                }
                if rd.active {
                    let raw_delta = (f64::from(p.x - rd.press.x) / f64::from(fm.pps) * fm.rate_hz).round() as i64;
                    let delta = if fm.snap_enabled {
                        let targets = collect_snap_targets(mt, &rd.clips, fm.ph_samples);
                        let cand = (rd.focus_start + raw_delta).max(0);
                        let (snapped, hit) = snap_sample(cand, &targets, fm.pps, fm.rate_hz);
                        self.snap_guide = hit;
                        snapped - rd.focus_start
                    } else {
                        self.snap_guide = None;
                        raw_delta
                    };
                    rd.target_delta = delta;
                    if let Some(&(tid, _, _)) = self.last_rows.iter().find(|(_, r, _)| p.y < r.bottom()).or(self.last_rows.last()) {
                        rd.target_track = tid;
                    }
                }
            }
            if down {
                self.right_drag = Some(rd);
            } else {
                self.snap_guide = None;
                if rd.active {
                    self.right_drop_menu = Some(RightDropMenu {
                        pos: rd.cur,
                        clips: rd.clips,
                        orig_track: rd.track,
                        target_track: rd.target_track,
                        delta_samples: rd.target_delta,
                    });
                }
                self.right_drag = None;
            }
        }

        // Show right-drag drop popup ("Move Here" / "Copy Here" / "Copy Unique Here").
        if let Some(dm) = self.right_drop_menu.clone() {
            let mut close_dm = false;
            egui::Area::new(egui::Id::new("mt-right-drop-popup")).fixed_pos(dm.pos).order(egui::Order::Foreground).show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(140.0);
                    if ui.button("Move Here").clicked() {
                        menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                        let order = mt.clip_tracks(TrackKind::Audio);
                        let at = |t: TrackId| order.iter().position(|x| *x == t);
                        let shift = match (at(dm.target_track), at(dm.orig_track)) {
                            (Some(to), Some(from)) => to as isize - from as isize,
                            _ => 0,
                        };
                        for cid in &dm.clips {
                            if let (Some(from_t), Some(cl)) = (mt.clip_track(*cid), mt.clip(*cid).cloned()) {
                                let to = at(from_t)
                                    .and_then(|i| usize::try_from(i as isize + shift).ok())
                                    .and_then(|i| order.get(i).copied())
                                    .unwrap_or(dm.target_track);
                                note(&mut actions.failure, mt.move_clip(*cid, to, (cl.start + dm.delta_samples).max(0)));
                            }
                        }
                        close_dm = true;
                    }
                    if ui.button("Copy Here").clicked() {
                        menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                        let earliest = dm.clips.iter().filter_map(|c| mt.clip(*c)).map(|c| c.start).min().unwrap_or(0);
                        match mt.duplicate_clips_to(&dm.clips, dm.target_track, (earliest + dm.delta_samples).max(0), false) {
                            Ok(made) => {
                                self.sel_clip = made.first().and_then(|c| Some((mt.clip_track(*c)?, *c)));
                                self.sel_clips = made;
                            }
                            Err(e) => actions.failure = Some(e.to_string()),
                        }
                        close_dm = true;
                    }
                    if ui.button("Copy Unique Here").clicked() {
                        menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                        let earliest = dm.clips.iter().filter_map(|c| mt.clip(*c)).map(|c| c.start).min().unwrap_or(0);
                        match mt.duplicate_clips_to(&dm.clips, dm.target_track, (earliest + dm.delta_samples).max(0), true) {
                            Ok(made) => {
                                self.sel_clip = made.first().and_then(|c| Some((mt.clip_track(*c)?, *c)));
                                self.sel_clips = made;
                            }
                            Err(e) => actions.failure = Some(e.to_string()),
                        }
                        close_dm = true;
                    }
                    ui.separator();
                    if ui.button("Cancel").clicked() {
                        close_dm = true;
                    }
                });
            });
            if close_dm || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.right_drop_menu = None;
            }
        }

        if let Some((tid, cid, is_start, new_edge)) = actions.trim_clip_to {
            let looped = mt.is_clip_looped(cid);
            if let Some(tr) = mt.session.track_mut(tid) {
                for pl in &mut tr.playlists {
                    if let Some(clip) = pl.clips.iter_mut().find(|c| c.id == cid) {
                        if is_start {
                            clip.trim_start_to(new_edge);
                        } else if looped {
                            clip.length = (new_edge - clip.start).max(1);
                        } else {
                            clip.trim_end_to(new_edge);
                        }
                    }
                    pl.sort();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_gain_scale_handles_finite_and_non_finite_db() {
        assert_eq!(clip_gain_scale(0.0), 1.0);
        assert!((clip_gain_scale(6.0) - 1.9953).abs() < 1e-3);
        assert_eq!(clip_gain_scale(60.0), 8.0, "a huge boost is clamped to the drawing limit");
        assert_eq!(clip_gain_scale(f32::NAN), 1.0);
        assert_eq!(clip_gain_scale(f32::INFINITY), 1.0);
        assert_eq!(clip_gain_scale(f32::NEG_INFINITY), 1.0);
    }

    #[test]
    fn draw_clip_waveform_handles_empty_peaks_and_nan_gain() {
        let empty = SourcePeaks { channels: 2, frames: 0, sample_rate: 48_000, bins_per_sec: 250.0, peaks: Vec::new() };
        let one = SourcePeaks { channels: 1, frames: 4, sample_rate: 48_000, bins_per_sec: 250.0, peaks: vec![vec![(-0.5, 0.5), (-0.25, 0.25)]] };
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let body = Rect::from_min_max(pos2(0.0, 0.0), pos2(120.0, 40.0));
            let colour = theme::rgb(128, 128, 128);
            draw_clip_waveform(ui.painter(), body, &empty, 0, 0, 0.0, colour);
            draw_clip_waveform(ui.painter(), body, &one, 0, 1000, f32::NAN, colour);
        });
        output.textures_delta.clear();
    }
}
