//! Main Multitrack editor timeline UI (`MtView::ui`), track lane interaction, and overlays.

mod actions;
mod input;
mod overlays;
mod row;

use egui::{Rect, vec2};
use wavcraft_core::Document;
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{BusId, SourceId};

use crate::theme;

use super::menu::{self, MtCmd, OpenFileEntry};
use super::state::{FrameActions, FrameMetrics, HSCROLL_H, MtView, header_w};

use overlays::compute_razor_hover_sample;
use row::RowDrawCtx;

impl MtView {
    /// The Multitrack editor: overview navigator, slim action strip, pinned time ruler and track
    /// headers, vertically scrolling timeline with horizontal lane scroll, snapping, live playback
    /// sync, and Move/Razor/Slip/TimeSelection/Marquee tools.
    pub fn ui(&mut self, ui: &mut egui::Ui, doc: Option<&Document>, open_files: &[OpenFileEntry], snap_enabled: bool) {
        self.last_open_files = open_files.to_vec();
        if self.mt.is_none() {
            self.draw_empty_session(ui);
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
        let pending = self.handle_shortcuts(ui, &ctx);
        let menu_state = self.menu_state(doc, open_files);

        let Some(mut mt) = self.mt.take() else { return };
        let pending = self.ui_session(ui, &ctx, &mut mt, doc, &menu_state, total_secs, snap_enabled, pending);
        self.mt = Some(mt);
        if let Some(cmd) = pending {
            self.run_cmd(cmd, doc);
        }
        self.sync_live_playback();
    }

    fn draw_empty_session(&mut self, ui: &mut egui::Ui) {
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
        let ph_x = ruler_lane.left() + (fm.ph_samples as f64 / fm.rate_hz) as f32 * fm.pps - fm.scroll_x;
        let razor_hover_sample = compute_razor_hover_sample(ui, mt, self.tool, ruler_lane, &fm);
        let row_ctx =
            RowDrawCtx { fm: &fm, buses: &buses, tick_xs: &tick_xs, ruler_left: ruler_lane.left(), ph_x, razor_hover_sample, drop_hover, menu_state };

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
                self.draw_track_row(ui, mt, id, &row_ctx, &mut actions);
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

        self.apply_frame_actions(mt, actions)
    }
}
