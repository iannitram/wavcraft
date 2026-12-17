//! Overview navigator, wheel handling, slim action strip, time ruler, horizontal scrollbar, and snap helpers.

use egui::{Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use wavcraft_core::Document;
use wavcraft_core::multitrack::soundcraft_model::{ChannelFormat, ClipId};
use wavcraft_core::multitrack::{AudioType, Multitrack};

use crate::{theme, wheel};

use super::menu;
use super::state::{
    FrameActions, FrameMetrics, HSCROLL_H, HeaderTab, MAX_ROW_H, MIN_ROW_H, MtTool, MtView, PropsForm, SNAP_PX, header_w, note, row_h, ruler_h,
};
use super::transport::format_mt_time;

/// A round step in seconds, at least `min` long.
pub(super) fn ruler_step(min: f32) -> f64 {
    [1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 300.0, 600.0].into_iter().find(|s| *s >= f64::from(min)).unwrap_or(3600.0)
}

/// Collect all snap targets in session samples: 0, playhead, selection edges, markers, and edges
/// of every clip not in `exclude`.
pub(super) fn collect_snap_targets(mt: &Multitrack, exclude: &[ClipId], playhead: i64) -> Vec<i64> {
    let mut out = Vec::with_capacity(32);
    out.push(0);
    out.push(playhead.max(0));
    let sel = mt.session.edit.selection;
    if sel.end > sel.start {
        out.push(sel.start);
        out.push(sel.end);
    }
    for m in &mt.session.markers {
        out.push(m.start);
        if m.end > m.start {
            out.push(m.end);
        }
    }
    for c in mt.session.all_clips() {
        if !exclude.contains(&c.id) {
            out.push(c.start);
            out.push(c.end());
        }
    }
    out
}

/// Snap `sample` to the nearest target within `SNAP_PX` screen pixels; returns `(result, snapped_to)`.
pub(super) fn snap_sample(sample: i64, targets: &[i64], px_per_sec: f32, rate_hz: f64) -> (i64, Option<i64>) {
    let tol = ((f64::from(SNAP_PX) / f64::from(px_per_sec.max(1.0))) * rate_hz).round().max(1.0) as i64;
    let best = targets.iter().copied().map(|t| (t, (t - sample).abs())).filter(|&(_, d)| d <= tol).min_by_key(|&(_, d)| d);
    match best {
        Some((t, _)) => (t, Some(t)),
        None => (sample, None),
    }
}

impl MtView {
    /// One frame's wheel over the Multitrack Editor, by zone (core `wheel`): the zones are the
    /// rects drawn on the last frame.
    pub(super) fn handle_wheel(&mut self, ui: &egui::Ui) {
        let input = crate::app::wheel_input(ui);
        let Some(pointer) = ui.input(|i| i.pointer.hover_pos()) else { return };
        if input.is_empty() || !ui.rect_contains_pointer(ui.max_rect()) {
            return;
        }
        let row = self.last_rows.iter().find(|(_, row, _)| row.contains(pointer)).copied();
        let zone = if self.last_nav_rect.is_some_and(|r| r.contains(pointer)) {
            wheel::WheelZone::Navigator
        } else if self.last_ruler_rect.is_some_and(|r| r.contains(pointer)) {
            wheel::WheelZone::TimeRuler
        } else if let Some((_, _, lane)) = row {
            if lane.contains(pointer) { wheel::WheelZone::TrackLanes } else { wheel::WheelZone::TrackHeaders }
        } else if let Some(canvas) = self.last_canvas_rect.filter(|r| r.contains(pointer)) {
            // A bus or the master row, or below the last track: the header column is the left one.
            let header_right = self.last_rows.first().map_or(canvas.left() + header_w(), |(_, r, _)| r.left() + header_w());
            if pointer.x < header_right { wheel::WheelZone::TrackHeaders } else { wheel::WheelZone::TrackLanes }
        } else {
            return;
        };
        let zoom_factor = 2.0; // the Waveform editor's default Zoom In / Out factor: 4/3 a notch
        match wheel::action(zone, input.mods, input.notches, input.sideways, zoom_factor) {
            wheel::WheelAction::ZoomTime(f) => {
                let old = self.px_per_sec.max(1.0);
                let new = (old * f as f32).clamp(4.0, 600.0);
                // Keep the time under the pointer (the navigator: the middle of the view) pinned.
                let lane_left = self.last_ruler_rect.map_or(pointer.x, |r| r.left() + header_w());
                let anchor_x = if zone == wheel::WheelZone::Navigator { lane_left + self.last_lane_width * 0.5 } else { pointer.x };
                let rel_x = (anchor_x - lane_left).max(0.0);
                let t = (rel_x + self.scroll_x) / old;
                self.px_per_sec = new;
                self.scroll_x = (t * new - rel_x).max(0.0);
            }
            wheel::WheelAction::ScrollTime(share) => {
                self.scroll_x = (self.scroll_x + share * self.last_lane_width.max(1.0)).max(0.0);
            }
            wheel::WheelAction::ScrollTracks(px) => self.scroll_y = (self.scroll_y + px).max(0.0),
            wheel::WheelAction::AllTrackHeights(f) => {
                // Every track by the same factor, keeping the point under the pointer where it is.
                let mut ids = self.mt.as_ref().map(Multitrack::track_ids).unwrap_or_default();
                ids.extend(self.mt.as_ref().map(Multitrack::bus_track_ids).unwrap_or_default());
                let (mut before, mut after) = (0.0_f32, 0.0_f32);
                for id in ids {
                    let h = self.track_heights.get(&id).copied().unwrap_or(row_h()).clamp(MIN_ROW_H, MAX_ROW_H);
                    let next = (h * f).clamp(MIN_ROW_H, MAX_ROW_H);
                    self.track_heights.insert(id, next);
                    (before, after) = (before + h, after + next);
                }
                if before > 0.0 {
                    let ratio = after / before;
                    let top = self.last_canvas_rect.map_or(pointer.y, |r| r.top());
                    let tracks_y = (pointer.y - top + self.scroll_y).max(0.0);
                    self.scroll_y = (tracks_y * ratio - (pointer.y - top)).max(0.0);
                }
            }
            _ => {}
        }
    }

    /// Full-width overview navigator bar above the Multitrack timeline: draws colored clip mini-bars
    /// for every track, the current visible viewport box, and the playhead; click or drag to pan.
    pub(super) fn draw_navigator(&mut self, ui: &mut egui::Ui, total_secs: f64) {
        let Some(mt) = &self.mt else { return };
        let nav_h = theme::metrics().workbench_mt_nav_height;
        let avail_w = ui.available_width().max(60.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(avail_w, nav_h), Sense::click_and_drag());
        self.last_nav_rect = Some(rect);
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, theme::pal().black);
        let total = total_secs.max(1.0);
        let ids = mt.track_ids();
        let track_n = ids.len().max(1);
        let band_h = ((rect.height() - 4.0) / track_n as f32).max(2.0);
        let rate = f64::from(mt.rate().max(1));
        for (ti, id) in ids.iter().enumerate() {
            let Some(t) = mt.session.track(*id) else { continue };
            let [r, g, b] = t.color;
            let col = theme::rgb(r, g, b);
            let y0 = rect.top() + 2.0 + ti as f32 * band_h;
            for c in t.clips() {
                let s0 = (c.start as f64 / rate) / total;
                let s1 = ((c.start + c.length) as f64 / rate) / total;
                let x0 = rect.left() + (s0.clamp(0.0, 1.0) as f32) * rect.width();
                let x1 = (rect.left() + (s1.clamp(0.0, 1.0) as f32) * rect.width()).max(x0 + 2.0);
                p.rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(x1, (y0 + band_h - 1.0).max(y0 + 1.5))), 0.0, col);
            }
        }
        // Visible viewport handle: sleek translucent frame with subtle border.
        let view_secs = f64::from(self.last_lane_width.max(1.0) / self.px_per_sec.max(1.0));
        let v0_frac = (f64::from(self.scroll_x) / f64::from(self.px_per_sec.max(1.0)) / total).clamp(0.0, 1.0) as f32;
        let v1_frac = ((f64::from(self.scroll_x) / f64::from(self.px_per_sec.max(1.0)) + view_secs) / total).clamp(0.0, 1.0) as f32;
        let vx0 = rect.left() + v0_frac * rect.width();
        let vx1 = (rect.left() + v1_frac * rect.width()).max(vx0 + 14.0).min(rect.right());
        let handle = Rect::from_min_max(pos2(vx0, rect.top() + 2.0), pos2(vx1, rect.bottom() - 2.0));
        p.rect_filled(handle, 3.0, theme::with_alpha(theme::pal().white, 24));
        p.rect_stroke(handle, 3.0, Stroke::new(1.5, theme::pal().text_dim), StrokeKind::Inside);

        // Playhead line in navigator.
        let ph_frac = (self.playhead_secs() / total).clamp(0.0, 1.0) as f32;
        let ph_x = rect.left() + ph_frac * rect.width();
        p.line_segment([pos2(ph_x, rect.top()), pos2(ph_x, rect.bottom())], Stroke::new(1.5, theme::pal().alert));
        p.line_segment([pos2(rect.left(), rect.bottom()), pos2(rect.right(), rect.bottom())], Stroke::new(1.0, theme::pal().divider));

        if (resp.clicked() || resp.dragged())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let center_frac = f64::from(((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0));
            let target_start = (center_frac * total - view_secs * 0.5).max(0.0);
            let max_scroll = ((total as f32 * self.px_per_sec) - self.last_lane_width).max(0.0);
            self.scroll_x = (target_start as f32 * self.px_per_sec).clamp(0.0, max_scroll);
        }
    }

    /// Slim 1-row Multitrack action strip with I/O and fx track-header mode toggles, add-track buttons,
    /// clip import, punch range, markers, and clip type filters.
    pub(super) fn draw_action_strip(&mut self, ui: &mut egui::Ui, mt: &mut Multitrack, doc: Option<&Document>, actions: &mut FrameActions) {
        egui::Frame::NONE.fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
            ui.horizontal(|ui| {
                let io_on = self.header_tab == HeaderTab::Io;
                let io_btn = egui::Button::new(egui::RichText::new("I/O").color(if io_on { theme::pal().accent } else { theme::pal().text_dim }))
                    .small()
                    .fill(if io_on { theme::pal().well } else { theme::pal().track_header });
                if ui.add(io_btn).on_hover_text("Show track Inputs & Outputs in track headers").clicked() {
                    self.header_tab = HeaderTab::Io;
                }
                let fx_on = self.header_tab == HeaderTab::Fx;
                let fx_btn = egui::Button::new(egui::RichText::new("fx").color(if fx_on { theme::pal().accent } else { theme::pal().text_dim }))
                    .small()
                    .fill(if fx_on { theme::pal().well } else { theme::pal().track_header });
                if ui.add(fx_btn).on_hover_text("Show track Effects summary in track headers").clicked() {
                    self.header_tab = HeaderTab::Fx;
                }
                ui.separator();
                if ui.small_button("+ Stereo").on_hover_text("Add stereo track").clicked() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.add_track(None, 2).map(|_| ()));
                }
                if ui.small_button("+ Mono").on_hover_text("Add mono track").clicked() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.add_track(None, 1).map(|_| ()));
                }
                if ui.small_button("+ 5.1").on_hover_text("Add 5.1 surround track").clicked() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.add_track_format(None, ChannelFormat::Surround51).map(|_| ()));
                }
                if ui.small_button("+ Bus").on_hover_text("Add stereo bus track").clicked() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.add_bus_track(None, ChannelFormat::Stereo).map(|_| ()));
                }
                ui.separator();
                let target = self.selected.filter(|id| mt.session.track(*id).is_some()).or_else(|| mt.track_ids().first().copied());
                if ui
                    .add_enabled(target.is_some(), egui::Button::new("Import Clip\u{2026}").small())
                    .on_hover_text("Import audio file onto the selected track at the playhead")
                    .clicked()
                    && let Some(t) = target
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Audio", &["wav", "wave", "bwf", "aif", "aiff", "flac", "mp3", "ogg", "m4a", "caf"])
                        .pick_file()
                {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    let at = if self.import_at > 0.0 { self.import_at } else { mt.playhead_seconds() };
                    note(&mut actions.failure, mt.add_clip_file(t, &path, at).map(|_| ()));
                }
                if ui
                    .add_enabled(target.is_some() && doc.is_some(), egui::Button::new("+ Open File").small())
                    .on_hover_text("Place open Waveform document on selected track")
                    .clicked()
                    && let (Some(t), Some(d)) = (target, doc)
                {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    let at = if self.import_at > 0.0 { self.import_at } else { mt.playhead_seconds() };
                    note(&mut actions.failure, mt.add_clip_document(t, d, at).map(|_| ()));
                }
                let sel = self.sel_clip.filter(|(t, c)| mt.session.track(*t).is_some_and(|t| t.clips().iter().any(|x| x.id == *c)));
                if ui
                    .add_enabled(sel.is_some(), egui::Button::new("Clip Props\u{2026}").small())
                    .on_hover_text("Edit selected clip gain, name, and tempo")
                    .clicked()
                    && let Some((t, c)) = sel
                {
                    let (cl, m) = (mt.session.track(t).and_then(|t| t.clips().iter().find(|x| x.id == c)).cloned(), mt.clip_tempo(c));
                    if let Some(cl) = cl {
                        let sr = f64::from(mt.rate().max(1));
                        self.props = Some(PropsForm {
                            track: t,
                            clip: c,
                            name: cl.name,
                            gain: cl.gain_db,
                            fade_in_ms: (cl.fade_in.len as f64 / sr * 1000.0) as f32,
                            fade_out_ms: (cl.fade_out.len as f64 / sr * 1000.0) as f32,
                            muted: cl.muted,
                            locked: cl.time_locked,
                            bpm: m.bpm.map(|b| b.to_string()).unwrap_or_default(),
                            beats: m.beats.map(|b| b.to_string()).unwrap_or_default(),
                            key: m.key.unwrap_or_default(),
                        });
                    }
                }
                ui.separator();
                ui.toggle_value(&mut self.show_punch, "Punch").on_hover_text("Toggle punch-in range controls");
                if self.show_punch {
                    let rate = mt.session.sample_rate;
                    let (mut pin, mut pout) = mt.punch.range.map_or((0.0, 0.0), |r| (rate.seconds(r.start), rate.seconds(r.end)));
                    let moved = ui.add(egui::DragValue::new(&mut pin).speed(0.1).range(0.0..=36_000.0).suffix(" s")).changed()
                        | ui.add(egui::DragValue::new(&mut pout).speed(0.1).range(0.0..=36_000.0).suffix(" s")).changed();
                    if moved {
                        note(&mut actions.failure, mt.punch.set(rate.samples(pin), rate.samples(pout.max(pin + 0.01))));
                    }
                    let mut on = mt.punch.on;
                    if ui.toggle_value(&mut on, "Active").changed() {
                        if on && mt.punch.range.is_none() {
                            actions.failure = Some("set a punch range first".into());
                        } else {
                            mt.punch.on = on;
                        }
                    }
                }
                if ui.small_button("+ Marker").on_hover_text("Add marker at playhead").clicked() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.add_marker_at_playhead().map(|_| ()));
                }
                if ui.small_button("+ Range").on_hover_text("Add marker from selection").clicked() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.add_marker_from_selection().map(|_| ()));
                }
                ui.separator();
                egui::ComboBox::from_id_salt("type-filter").selected_text(mt.type_filter.map_or("All clips", AudioType::label)).show_ui(ui, |ui| {
                    ui.selectable_value(&mut mt.type_filter, None, "All clips");
                    for t in AudioType::ALL {
                        ui.selectable_value(&mut mt.type_filter, Some(t), t.label());
                    }
                });
                if !self.sel_clips.is_empty() {
                    let sel_ids = self.sel_clips.clone();
                    let kinds = sel_ids.iter().map(|c| mt.clip_type(*c)).collect::<Vec<_>>();
                    let current = match kinds.first() {
                        Some(k) if kinds.iter().all(|x| x == k) => k.map_or("Type: None", AudioType::label),
                        Some(_) => "Type: Mixed",
                        None => "Type: -",
                    };
                    egui::ComboBox::from_id_salt("clip-type").selected_text(current).show_ui(ui, |ui| {
                        for t in AudioType::ALL {
                            if ui.selectable_label(false, t.label()).clicked() {
                                menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                                note(&mut actions.failure, mt.set_clip_type(&sel_ids, Some(t)));
                            }
                        }
                        if ui.selectable_label(false, "None").clicked() {
                            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                            note(&mut actions.failure, mt.set_clip_type(&sel_ids, None));
                        }
                    });
                }
                if let Some(m) = &self.message {
                    ui.colored_label(theme::pal().alert, m);
                }
            });
        });
    }

    /// Pinned Time Ruler above the tracks (header column pinned left; time ticks scroll by `-scroll_x`).
    /// Returns `(ruler_lane, tick_xs)` for downstream lane gridlines and coordinate mapping.
    pub(super) fn draw_time_ruler(&mut self, ui: &mut egui::Ui, mt: &mut Multitrack, fm: &FrameMetrics) -> (Rect, Vec<f32>) {
        let (rr, ruler_resp) = ui.allocate_exact_size(vec2(fm.avail_w, ruler_h()), Sense::click_and_drag());
        self.last_ruler_rect = Some(rr);
        let ruler_hdr = Rect::from_min_size(rr.min, vec2(header_w() - theme::metrics().space_xs, ruler_h()));
        let ruler_lane = Rect::from_min_size(pos2(rr.left() + header_w(), rr.top()), vec2(fm.avail_lane_w, ruler_h()));
        let ruler_p = ui.painter_at(rr);
        ruler_p.rect_filled(rr, 0.0, theme::pal().ruler);
        ruler_p.line_segment([pos2(rr.left(), rr.bottom()), pos2(rr.right(), rr.bottom())], Stroke::new(1.0, theme::pal().divider));
        ruler_p.line_segment([pos2(ruler_hdr.right(), rr.top()), pos2(ruler_hdr.right(), rr.bottom())], Stroke::new(2.0, theme::pal().well));
        ruler_p.text(
            pos2(ruler_hdr.left() + 8.0, ruler_hdr.center().y),
            egui::Align2::LEFT_CENTER,
            "Tracks",
            egui::FontId::proportional(theme::metrics().text_small),
            theme::pal().text_dim,
        );

        let time_at_ruler = |x: f32| f64::from(((x - ruler_lane.left() + fm.scroll_x) / fm.pps).max(0.0));
        if let Some(p) = ruler_resp.interact_pointer_pos().filter(|p| p.x >= ruler_lane.left()) {
            if ruler_resp.drag_started() {
                self.ruler_drag = Some(time_at_ruler(p.x));
            }
            if let (true, Some(a)) = (ruler_resp.dragged(), self.ruler_drag) {
                if self.tool == MtTool::TimeSelection || self.tool == MtTool::Marquee {
                    let _ = mt.set_selection(a, time_at_ruler(p.x));
                } else {
                    let t = time_at_ruler(p.x);
                    let _ = (mt.set_playhead(t), mt.set_selection(t, t));
                }
            }
            if ruler_resp.clicked() {
                let t = time_at_ruler(p.x);
                let _ = (mt.set_playhead(t), mt.set_selection(t, t));
            }
        }
        if ruler_resp.drag_stopped() {
            self.ruler_drag = None;
        }

        let rlp = ui.painter_at(ruler_lane);
        let step = ruler_step(80.0 / fm.pps);
        let vis_start_s = f64::from((fm.scroll_x / fm.pps).max(0.0));
        let vis_end_s = vis_start_s + f64::from(fm.avail_lane_w / fm.pps) + step;
        let mut tick_xs: Vec<f32> = Vec::new();
        let mut s = (vis_start_s / step).floor() * step;
        while s <= vis_end_s {
            let x = ruler_lane.left() + s as f32 * fm.pps - fm.scroll_x;
            if x >= ruler_lane.left() - 2.0 && x <= ruler_lane.right() + 2.0 {
                tick_xs.push(x);
                rlp.line_segment([pos2(x, ruler_lane.bottom() - 6.0), pos2(x, ruler_lane.bottom())], Stroke::new(1.0, theme::pal().divider));
                rlp.text(
                    pos2(x + 4.0, ruler_lane.top() + 3.0),
                    egui::Align2::LEFT_TOP,
                    format_mt_time(s),
                    egui::FontId::monospace(theme::metrics().text_10),
                    theme::pal().text_dim,
                );
            }
            s += step;
        }
        let xs = |samples: i64| ruler_lane.left() + (samples as f64 / fm.rate_hz) as f32 * fm.pps - fm.scroll_x;
        for m in &mt.session.markers {
            let (x0, x1) = (xs(m.start), xs(m.end));
            if x1 < ruler_lane.left() - 80.0 || x0 > ruler_lane.right() + 80.0 {
                continue;
            }
            let mcol = if m.comments.contains("type=subclip") {
                theme::pal().accent
            } else if m.comments.contains("type=cd_track") {
                theme::pal().ok
            } else if m.comments.contains("type=cart_timer") {
                theme::pal().alert
            } else {
                theme::pal().marker
            };
            if m.end > m.start {
                rlp.rect_filled(
                    Rect::from_min_max(pos2(x0, ruler_lane.bottom() - 8.0), pos2(x1.max(x0 + 2.0), ruler_lane.bottom())),
                    0.0,
                    mcol.gamma_multiply(0.45),
                );
            }
            rlp.line_segment([pos2(x0, ruler_lane.top()), pos2(x0, ruler_lane.bottom())], Stroke::new(1.5, mcol));
            rlp.text(
                pos2(x0 + 3.0, ruler_lane.top() + 10.0),
                egui::Align2::LEFT_TOP,
                &m.name,
                egui::FontId::proportional(theme::metrics().text_10),
                mcol,
            );
        }
        if let Some(r) = mt.punch.range {
            let band = Rect::from_min_max(pos2(xs(r.start), ruler_lane.top() + 12.0), pos2(xs(r.end), ruler_lane.bottom()));
            let c = if mt.punch.on { theme::pal().alert } else { theme::pal().text_faint };
            rlp.rect_filled(band, 0.0, c.gamma_multiply(0.45));
        }
        if let Some((a, b)) = mt.selection_seconds() {
            let r = Rect::from_min_max(
                pos2(ruler_lane.left() + a as f32 * fm.pps - fm.scroll_x, ruler_lane.top()),
                pos2(ruler_lane.left() + b as f32 * fm.pps - fm.scroll_x, ruler_lane.bottom()),
            );
            rlp.rect_filled(r, 0.0, theme::pal().selection);
        }
        let ph_x = xs(fm.ph_samples);
        if ph_x >= ruler_lane.left() - 6.0 && ph_x <= ruler_lane.right() + 6.0 {
            let cap = Rect::from_center_size(
                pos2(ph_x, ruler_lane.bottom() - 5.0),
                vec2(theme::metrics().multitrack_playhead_cap, theme::metrics().multitrack_playhead_cap),
            );
            rlp.rect_filled(cap, 2.0, theme::pal().accent);
        }
        if let Some(sg) = self.snap_guide {
            let sg_x = xs(sg);
            rlp.line_segment([pos2(sg_x, ruler_lane.top()), pos2(sg_x, ruler_lane.bottom())], Stroke::new(1.5, theme::pal().accent));
        }

        (ruler_lane, tick_xs)
    }

    /// Sleek horizontal timeline scrollbar pinned beneath the lanes (headers stay fixed).
    pub(super) fn draw_hscroll(&mut self, ui: &mut egui::Ui, fm: &FrameMetrics) {
        let (hrow, hresp) = ui.allocate_exact_size(vec2(fm.avail_w, HSCROLL_H), Sense::click_and_drag());
        let hbar = Rect::from_min_size(pos2(hrow.left() + header_w(), hrow.top()), vec2(fm.avail_lane_w, HSCROLL_H));
        let hp = ui.painter_at(hrow);
        hp.rect_filled(hrow, 0.0, theme::pal().well);
        hp.rect_filled(hbar, 0.0, theme::pal().track_lane);
        if fm.max_scroll_x > 1.0 {
            let thumb_w = ((fm.avail_lane_w / fm.content_w) * hbar.width()).clamp(24.0, hbar.width());
            let frac = (self.scroll_x / fm.max_scroll_x).clamp(0.0, 1.0);
            let thumb_x = hbar.left() + frac * (hbar.width() - thumb_w);
            let thumb =
                Rect::from_min_size(pos2(thumb_x, hbar.top() + theme::metrics().space_xs), vec2(thumb_w, HSCROLL_H - theme::metrics().space_s));
            hp.rect_filled(thumb, 3.0, if hresp.hovered() || hresp.dragged() { theme::pal().accent } else { theme::pal().divider });
            if (hresp.clicked() || hresp.dragged())
                && let Some(pt) = hresp.interact_pointer_pos()
                && pt.x >= hbar.left()
            {
                let travel = (hbar.width() - thumb_w).max(1.0);
                let new_frac = ((pt.x - hbar.left() - thumb_w * 0.5) / travel).clamp(0.0, 1.0);
                self.scroll_x = new_frac * fm.max_scroll_x;
            }
        }
    }
}
