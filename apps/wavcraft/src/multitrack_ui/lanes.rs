//! Main Multitrack editor timeline UI (`MtView::ui`), track lane interaction, and overlays.

use egui::{Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use wavcraft_core::Document;
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{BusId, ChannelFormat, Route, SourceId, TrackKind};

use crate::mt_rack::MtRackMode;
use crate::theme;

use super::automation::automation_row;
use super::clips::LaneClipCtx;
use super::header::TrackHeaderInfo;
use super::menu::{self, MtCmd, MtMarkerKind, MtRequest, OpenFileEntry};
use super::ruler::{collect_snap_targets, snap_sample};
use super::state::{FrameActions, FrameMetrics, HSCROLL_H, MAX_ROW_H, MIN_ROW_H, MarqueeDrag, MtTool, MtView, header_w, note, row_h};

impl MtView {
    /// The Multitrack editor: overview navigator, slim action strip, pinned time ruler and track
    /// headers, vertically scrolling timeline with horizontal lane scroll, snapping, live playback
    /// sync, and Move/Razor/Slip/TimeSelection/Marquee tools.
    pub fn ui(&mut self, ui: &mut egui::Ui, doc: Option<&Document>, open_files: &[OpenFileEntry], snap_enabled: bool) {
        self.last_open_files = open_files.to_vec();
        if self.mt.is_none() {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.heading("Multitrack Editor");
                    ui.add_space(theme::metrics().space_m);
                    ui.horizontal(|ui| {
                        if ui.button("Quick New Session (48 kHz, 6 Tracks)").clicked() {
                            self.ensure_session();
                        }
                        if ui.button("New Session with Options\u{2026}").clicked() {
                            self.open_dialog();
                        }
                        if ui.button("Open Session\u{2026}").clicked() {
                            self.open_session_dialog();
                        }
                    });
                });
            });
            return;
        }
        // Refresh waveform peak caches before taking a mutable borrow of `self.mt`.
        let needed_sources: Vec<SourceId> = self
            .mt
            .as_ref()
            .map(|mt| mt.session.tracks.iter().flat_map(|t| t.clips().iter().filter_map(|c| c.source())).collect())
            .unwrap_or_default();
        for src in needed_sources {
            self.ensure_peaks(src);
        }

        let total_secs = self.mt.as_ref().map_or(60.0, |mt| (mt.end_seconds() + 30.0).max(120.0));
        self.draw_navigator(ui, total_secs);
        // The wheel, after Audition (`wheel` has the table): over the lanes it scrolls the track list,
        // over the headers (or with Alt) it zooms every track's height, Shift+wheel scrolls time and
        // Ctrl+wheel zooms time; over the ruler or the navigator it zooms time.
        self.handle_wheel(ui);
        let ctx = ui.ctx().clone();
        self.menu_dialogs(&ctx);
        // A command from a right-click menu or a Multitrack shortcut, run once the frame lets go of
        // the session.
        let mut pending: Option<MtCmd> = None;
        if !ctx.egui_wants_keyboard_input() {
            let (v_key, r_key, y_key, t_key, split, split_all, ripple, gain_key, nudge_l, nudge_r, cd_marker) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::V) && i.modifiers.is_none(),
                    i.key_pressed(egui::Key::R) && i.modifiers.is_none(),
                    i.key_pressed(egui::Key::Y) && i.modifiers.is_none(),
                    i.key_pressed(egui::Key::T) && i.modifiers.is_none(),
                    i.key_pressed(egui::Key::K) && i.modifiers.command_only(),
                    i.key_pressed(egui::Key::K) && i.modifiers.command && i.modifiers.alt && i.modifiers.shift,
                    i.key_pressed(egui::Key::Backspace) && i.modifiers.shift_only(),
                    i.key_pressed(egui::Key::G) && i.modifiers.shift_only(),
                    i.key_pressed(egui::Key::ArrowLeft) && i.modifiers.alt && !i.modifiers.command,
                    i.key_pressed(egui::Key::ArrowRight) && i.modifiers.alt && !i.modifiers.command,
                    i.key_pressed(egui::Key::M) && i.modifiers.shift_only(),
                )
            });
            if v_key {
                self.tool = MtTool::Move;
            } else if r_key {
                self.tool = MtTool::Razor;
            } else if y_key {
                self.tool = MtTool::Slip;
            } else if t_key {
                self.tool = MtTool::TimeSelection;
            }
            if split_all {
                pending = Some(MtCmd::SplitAll);
            } else if split {
                pending = Some(MtCmd::Split);
            } else if ripple {
                pending = Some(MtCmd::RippleClips);
            } else if gain_key {
                pending = Some(MtCmd::InlineClipGain);
            } else if nudge_l {
                pending = Some(MtCmd::NudgeLeft);
            } else if nudge_r {
                pending = Some(MtCmd::NudgeRight);
            } else if cd_marker {
                pending = Some(MtCmd::AddMarker(MtMarkerKind::CdTrack));
            }
        }
        let menu_state = self.menu_state(doc, open_files);

        let Some(mut mt) = self.mt.take() else { return };
        let pending = self.ui_session(ui, &ctx, &mut mt, doc, &menu_state, total_secs, snap_enabled, pending);
        self.mt = Some(mt);
        if let Some(cmd) = pending {
            self.run_cmd(cmd, doc);
        }
        self.sync_live_playback();
    }

    #[allow(clippy::too_many_arguments)]
    fn ui_session(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        mt: &mut Multitrack,
        doc: Option<&Document>,
        menu_state: &menu::MenuState,
        total_secs: f64,
        snap_enabled: bool,
        initial_pending: Option<MtCmd>,
    ) -> Option<MtCmd> {
        let mut actions = FrameActions { pending: initial_pending, ..Default::default() };
        let end_frames = mt.session.content_end();
        self.transport.tick(end_frames);
        if self.transport.is_playing() || self.recorder.is_some() {
            ui.ctx().request_repaint();
        }

        // Slim 1-row Multitrack action strip with I/O and fx track-header mode toggles.
        self.draw_action_strip(ui, mt, doc, &mut actions);

        ui.separator();
        let avail_w = ui.available_width().max(header_w() + 120.0);
        let avail_lane_w = (avail_w - header_w()).max(120.0);
        self.last_lane_width = avail_lane_w;

        let content_w = (total_secs as f32 * self.px_per_sec).max(avail_lane_w);
        let max_scroll_x = (content_w - avail_lane_w).max(0.0);
        self.scroll_x = self.scroll_x.clamp(0.0, max_scroll_x);

        let fm = FrameMetrics {
            avail_w,
            avail_lane_w,
            content_w,
            max_scroll_x,
            rate_hz: f64::from(mt.rate().max(1)),
            pps: self.px_per_sec.max(1.0),
            scroll_x: self.scroll_x,
            ph_samples: if self.transport.is_playing() { self.transport.position() } else { mt.session.edit.playhead },
            snap_enabled,
        };

        let mut ids = mt.track_ids();
        ids.extend(mt.bus_track_ids());
        let buses: Vec<(BusId, String)> = mt.session.busses.iter().map(|b| (b.id, b.name.clone())).collect();
        let drop_hover = self.drop_hover_pos;

        // Pinned Time Ruler above the tracks (header column pinned left; time ticks scroll by -scroll_x).
        let (ruler_lane, tick_xs) = self.draw_time_ruler(ui, mt, &fm);
        let xs = |samples: i64| ruler_lane.left() + (samples as f64 / fm.rate_hz) as f32 * fm.pps - fm.scroll_x;
        let ph_x = xs(fm.ph_samples);

        // Precompute razor hover sample when Razor tool is active.
        let razor_hover_sample: Option<i64> = if self.tool == MtTool::Razor {
            ui.input(|i| i.pointer.hover_pos()).filter(|p| p.x >= ruler_lane.left() && p.x <= ruler_lane.right()).map(|p| {
                let raw = (f64::from((p.x - ruler_lane.left() + fm.scroll_x).max(0.0)) / f64::from(fm.pps) * fm.rate_hz).round() as i64;
                if snap_enabled {
                    let targets = collect_snap_targets(mt, &[], fm.ph_samples);
                    snap_sample(raw, &targets, fm.pps, fm.rate_hz).0
                } else {
                    raw
                }
            })
        } else {
            None
        };

        self.last_rows.clear();
        let track_area_h = (ui.available_height() - HSCROLL_H - 2.0).max(60.0);
        let canvas_origin = ui.cursor().min;
        self.last_canvas_rect = Some(Rect::from_min_size(canvas_origin, vec2(fm.avail_w, track_area_h)));

        // Track stack: VERTICAL scroll ONLY so track headers stay permanently pinned at the left!
        let area = egui::ScrollArea::vertical()
            .id_salt("mt-tracks-vscroll")
            .max_height(track_area_h)
            .auto_shrink([false, false])
            .vertical_scroll_offset(self.scroll_y)
            .scroll_source(egui::scroll_area::ScrollSource { mouse_wheel: false, ..Default::default() });
        let scroll_out = area.show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, theme::metrics().line_width);
            for id in ids {
                let Some(t) = mt.session.track(id) else { continue };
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
                let orig_pan =
                    if t.mixer.pan.len() >= 2 { (t.mixer.pan[0] + t.mixer.pan[1]) * 0.5 } else { t.mixer.pan.first().copied().unwrap_or(0.0) };
                let orig_arm = t.mixer.record_arm;
                let row_h = self.track_heights.get(&id).copied().unwrap_or(row_h()).clamp(MIN_ROW_H, MAX_ROW_H);
                let (row, _) = ui.allocate_exact_size(vec2(fm.avail_w, row_h), Sense::hover());
                let header = Rect::from_min_size(row.min, vec2(header_w() - theme::metrics().space_xs, row_h));
                let lane = Rect::from_min_size(pos2(row.left() + header_w(), row.top()), vec2(fm.avail_lane_w, row_h));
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
                let mute = self.draw_track_header(ui, mt, &hdr_info, &buses, &mut actions);

                // Timeline lane (clipped to `lane`, scrolled horizontally by `-scroll_x`).
                let mut lane_resp = ui.interact(lane, ui.id().with(("lane", id.0)), Sense::click_and_drag());
                if self.tool == MtTool::Razor || self.tool == MtTool::Marquee {
                    lane_resp = lane_resp.on_hover_cursor(egui::CursorIcon::Crosshair);
                }
                let sec_at = |x: f32| (f64::from(x - lane.left() + fm.scroll_x) / f64::from(fm.pps)).max(0.0);
                let time_tool = self.tool == MtTool::TimeSelection;
                let marquee_tool = self.tool == MtTool::Marquee;
                if (lane_resp.clicked() || lane_resp.drag_started() || lane_resp.secondary_clicked()) && !time_tool && !marquee_tool {
                    self.selected = Some(id);
                    if !lane_resp.secondary_clicked() && !ui.input(|i| i.modifiers.shift || i.modifiers.command) && self.tool == MtTool::Move {
                        self.sel_clip = None;
                        self.sel_clips.clear();
                    }
                }
                if lane_resp.clicked()
                    && time_tool
                    && let Some(pp) = lane_resp.interact_pointer_pos()
                {
                    let sec = sec_at(pp.x);
                    self.selected = Some(id);
                    self.sel_clip = mt.visible_clip_at(id, sec).map(|c| (id, c));
                    self.sel_clips = self.sel_clip.map(|(_, c)| c).into_iter().collect();
                    let _ = (mt.set_playhead(sec), mt.set_selection(sec, sec));
                }
                if lane_resp.drag_started()
                    && time_tool
                    && let Some(origin) = ui.input(|i| i.pointer.press_origin()).or_else(|| lane_resp.interact_pointer_pos())
                {
                    self.selected = Some(id);
                    self.lane_drag = Some(sec_at(origin.x));
                }
                if lane_resp.dragged()
                    && let (Some(a), Some(pp)) = (self.lane_drag, lane_resp.interact_pointer_pos())
                {
                    let b = sec_at(pp.x);
                    let _ = (mt.set_selection(a, b), mt.set_playhead(a.min(b)));
                }
                if lane_resp.drag_stopped() {
                    self.lane_drag = None;
                }
                if lane_resp.drag_started()
                    && marquee_tool
                    && let Some(origin) = ui.input(|i| i.pointer.press_origin()).or_else(|| lane_resp.interact_pointer_pos())
                {
                    self.selected = Some(id);
                    self.marquee_drag = Some(MarqueeDrag { origin, cur: origin });
                }
                if lane_resp.clicked()
                    && marquee_tool
                    && let Some(pp) = lane_resp.interact_pointer_pos()
                {
                    let sec = sec_at(pp.x);
                    self.selected = Some(id);
                    let _ = (mt.set_playhead(sec), mt.set_selection(sec, sec));
                    self.sel_clip = None;
                    self.sel_clips.clear();
                }
                lane_resp.context_menu(|ui| {
                    if let Some(c) = menu::lane_menu(ui, menu_state) {
                        actions.pending = Some(c);
                    }
                });

                let p = ui.painter_at(lane);
                for &tx in &tick_xs {
                    p.line_segment([pos2(tx, lane.top()), pos2(tx, lane.bottom())], Stroke::new(1.0, theme::pal().hairline));
                }

                let clip_ctx = LaneClipCtx { id, lane, row_h, track_color: [r, g, b], mute, razor_hover_sample, menu_state, fm: &fm };
                self.draw_lane_clips(ui, &p, mt, &clips, &clip_ctx, &mut actions);

                // The time selection: a light veil over the lane and its clips, as in Audition.
                if let Some((a, b)) = mt.selection_seconds() {
                    let sr = Rect::from_min_max(
                        pos2(lane.left() + a as f32 * fm.pps - fm.scroll_x, lane.top()),
                        pos2(lane.left() + b as f32 * fm.pps - fm.scroll_x, lane.bottom()),
                    );
                    p.rect_filled(sr, 0.0, theme::selection_veil());
                    p.rect_stroke(sr, 0.0, Stroke::new(1.0, theme::selection_edge()), StrokeKind::Inside);
                }
                // Playhead vertical red line across every track lane.
                p.line_segment([pos2(ph_x, lane.top()), pos2(ph_x, lane.bottom())], Stroke::new(1.5, theme::pal().alert));
                // Active snap guide line.
                if let Some(sg) = self.snap_guide {
                    let sg_x = xs(sg);
                    p.line_segment([pos2(sg_x, lane.top()), pos2(sg_x, lane.bottom())], Stroke::new(1.5, theme::pal().accent));
                }
                // Razor vertical cut cursor preview.
                if let Some(rs) = razor_hover_sample {
                    let rx = xs(rs);
                    p.line_segment([pos2(rx, lane.top()), pos2(rx, lane.bottom())], Stroke::new(1.0, theme::pal().caution));
                }
                // Right-drag ghost outline preview.
                if let Some(rd) = &self.right_drag
                    && rd.active
                    && rd.target_track == id
                {
                    let gx0 = xs((rd.focus_start + rd.target_delta).max(0));
                    let gw = ((rd.focus_len as f64 / fm.rate_hz) as f32 * fm.pps).max(6.0);
                    let gr = Rect::from_min_size(pos2(gx0, lane.top() + theme::metrics().space_xs), vec2(gw, row_h - theme::metrics().space_s));
                    p.rect_filled(gr, 2.0, theme::pal().accent_fill);
                    p.rect_stroke(gr, 2.0, Stroke::new(2.0, theme::pal().accent), StrokeKind::Inside);
                }
                // Live drag-and-drop highlight on the hovered track lane and drop time cursor.
                if let Some(dpos) = drop_hover
                    && row.contains(dpos)
                {
                    p.rect_filled(lane, 0.0, theme::pal().accent_fill);
                    p.rect_stroke(lane, 0.0, Stroke::new(2.0, theme::pal().accent), StrokeKind::Inside);
                    let dx = if dpos.x >= lane.left() { dpos.x.min(lane.right()) } else { ph_x };
                    p.line_segment([pos2(dx, lane.top()), pos2(dx, lane.bottom())], Stroke::new(2.0, theme::pal().accent));
                }
                if self.lanes.contains_key(&id) {
                    automation_row(
                        ui,
                        mt,
                        id,
                        fm.avail_w,
                        fm.avail_lane_w,
                        fm.scroll_x,
                        fm.pps,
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
            // The master track, always at the bottom: its own pinned header + fader and mute.
            self.draw_master_row(ui, mt, &fm, ph_x, &mut actions);
            if mt.track_count() == 0 {
                ui.label("No tracks yet: click + Stereo or + Mono above.");
            }
        });
        self.scroll_y = scroll_out.state.offset.y;

        // Paint 2D Marquee drag box over the viewport while active.
        self.handle_marquee_drag(ui, mt, ruler_lane, &fm);

        // Sleek horizontal timeline scrollbar pinned beneath the lanes (headers stay fixed).
        self.draw_hscroll(ui, &fm);

        // Apply post-lane clip interactions (Razor, Slip, Move, Right-drag, Trim).
        self.handle_clip_interactions(ui, ctx, mt, &fm, &mut actions);

        if let Some((tid, bid)) = actions.route_track {
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            note(&mut actions.failure, mt.route_track_to_bus(tid, bid));
        }
        if let Some(id) = actions.remove {
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            self.sel_clips.clear();
            if self.selected == Some(id) {
                self.selected = None;
            }
            note(&mut actions.failure, mt.remove_track(id));
        }
        if (actions.trim_ended || actions.vol_drag_ended) && self.undo.last().is_some_and(|s| s.matches(mt)) {
            self.undo.pop();
        }
        if let Some(tid) = actions.focus_fx_track {
            self.selected = Some(tid);
            self.rack.mode = MtRackMode::Track;
            self.request = Some(MtRequest::FocusEffectsRack);
        }
        if actions.failure.is_some() {
            self.message = actions.failure;
        }
        actions.pending
    }
}
