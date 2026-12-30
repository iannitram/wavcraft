//! Workbench top-level layout orchestration, overlays, and new-session dialog.

use crate::app::*;

impl WaveApp {
    /// The Podcast face's one panel beside the editor: the current step's own (none at Record and
    /// Clean). It has no tab, menu or divider, and nothing about it is saved.
    pub(in crate::app) fn step_panel(&mut self, ui: &mut egui::Ui) {
        let shown = faces::panels_shown(self.face, self.step);
        let Some(&id) = shown.get(1) else { return };
        egui::Panel::right("step-panel").resizable(false).exact_size(panel_body_width(id)).show(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ui.strong(panels::by_id(id).map_or(id, |p| p.title));
            ui.separator();
            self.panel_body(id, ui);
        });
    }

    /// Two-pane workbench layout: menu bar, single compact toolbar (Waveform / Multitrack switcher,
    /// tools, quick theme & layout toggle), full-height two-pane left column (Files/History/Favorites
    /// over Markers/Properties/Effects Rack, no right dock), and full-width center column with
    /// Editor/Mixer tabs, integrated Timecode/Transport/Zoom bar, and side-by-side Levels +
    /// Selection/View bottom strip.
    pub(in crate::app) fn ui_workbench(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // The Podcast face draws the editor and the step's own panel only (M1.6).
        let studio = self.face == settings::Face::Studio;
        let m = theme::metrics();
        egui::Panel::top("menu").show(ui, |ui| self.menu(ui));
        self.editor_screen_rect = None;
        self.toolbar_rect = None;
        let toolbar = egui::Panel::top("workbench-toolbar").show(ui, |ui| self.workbench_toolbar(ui));
        self.toolbar_rect = Some(toolbar.response.rect);
        // The Podcast face's step bar (M1.5): four step buttons under the toolbar.
        if self.face == settings::Face::Podcast {
            egui::Panel::top("step_bar").show(ui, |ui| self.step_bar(ui));
        }
        egui::Panel::bottom("status").show(ui, |ui| self.status(ui));
        self.workbench_overlays(ui, &ctx, studio, &m);
        self.tab_rects.clear();
        self.zone_rects.clear();
        self.hover_next = None;
        self.workbench_left_zone(ui, studio, &m);
        self.workbench_center_zone(ui, studio, &m);
    }

    /// Render the workbench stats, video, metadata, session dialogs, and clip-edit banner.
    pub(in crate::app) fn workbench_overlays(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, studio: bool, m: &theme::Metrics) {
        if studio && self.meters.show_stats {
            let target = self.editor.as_ref().map(|e| {
                let state = e.history.current().clone();
                let (range, scope) = if self.selection.is_empty() {
                    (0..state.len_frames(), "the whole file")
                } else {
                    (self.selection.start() as u64..self.selection.end() as u64, "the selection")
                };
                (state, range, scope.to_string())
            });
            self.meters.stats_window(ctx, target);
        }
        let session_shot = if self.mtv.show {
            self.mtv.mt.as_ref().and_then(|mt| {
                let secs =
                    if self.mtv.transport.is_playing() { self.mtv.transport.position() as f64 / f64::from(mt.rate()) } else { mt.playhead_seconds() };
                mt.video_at(secs)
            })
        } else {
            None
        };
        if let Some(shot) = &session_shot {
            self.sync_session_video(&shot.path, ctx);
        }
        if studio && self.show_video && self.video.is_some() {
            let secs = if session_shot.is_some() { session_shot.as_ref().map(|s| s.movie_secs) } else { self.playhead_secs() };
            if let Some(v) = self.video.as_mut() {
                if let Some(secs) = secs {
                    v.follow(secs);
                }
                egui::Panel::right("video").default_size(m.video_panel_width).show(ui, |ui| v.ui(ui));
            }
        }
        if studio && self.show_metadata {
            egui::Panel::right("metadata").default_size(m.metadata_panel_width).show(ui, |ui| self.metadata_panel(ui));
        }
        self.new_session_dialog(ctx);
        self.mtv.props_ui(ctx);
        self.mtv.rack_windows(ctx);
        self.take_mt_request(ctx);
        if let Some((track, i)) = self.mtv.edit_request.take() {
            let r = self.edit_clip_source(track, i, ctx);
            self.report(r);
        }
        if self.clip_edit.is_some() && !self.mtv.show {
            egui::Panel::top("clip_edit_bar").show(ui, |ui| {
                ui.horizontal(|ui| {
                    let name = self.clip_edit.as_ref().map(|c| c.name.clone()).unwrap_or_default();
                    ui.label(format!("Editing the source of clip \u{201c}{name}\u{201d}: its clips change when you return."));
                    if ui.button("Return to session").clicked() {
                        let r = self.return_to_session(ctx).map(|_| ());
                        self.report(r);
                    }
                });
            });
        }
    }

    /// The New Multitrack Session dialog; when it makes a session, the Multitrack Editor comes up.
    pub(in crate::app) fn new_session_dialog(&mut self, ctx: &egui::Context) {
        let had = self.mtv.mt.is_some();
        self.mtv.dialog_ui(ctx);
        if !had && self.mtv.mt.is_some() {
            self.mtv.show = true;
            self.cdv.show = false;
            self.workbench_center_tab = WorkbenchCenterTab::Editor;
        }
    }
}
