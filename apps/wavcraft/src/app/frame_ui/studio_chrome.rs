//! Per-frame Studio/Podcast top panels, status bar, levels, video, and metadata panel.

use crate::app::*;

impl WaveApp {
    /// Draws top bars, status bar, levels, stats window, video, and metadata panels.
    pub(in crate::app) fn frame_ui_studio_chrome(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> bool {
        egui::Panel::top("menu").show(ui, |ui| self.menu(ui));
        if self.docs.len(self.editor.is_some()) > 1 {
            egui::Panel::top("docs").show(ui, |ui| self.doc_tabs(ui));
        }
        self.editor_screen_rect = None;
        self.toolbar_rect = None;
        let toolbar = egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        self.toolbar_rect = Some(toolbar.response.rect);
        egui::Panel::top("tools").show(ui, |ui| self.tools_bar(ui));
        // The Podcast face's step bar (M1.5): four step buttons under the toolbar.
        if self.face == settings::Face::Podcast {
            egui::Panel::top("step_bar").show(ui, |ui| self.step_bar(ui));
        }
        egui::Panel::bottom("status").show(ui, |ui| self.status(ui));
        // The Podcast face draws the editor and the step's own panel only (M1.6).
        let studio = self.face == settings::Face::Studio;
        if studio && self.meters.show_levels {
            egui::Panel::bottom("levels").resizable(true).show(ui, |ui| {
                self.input_strip(ui);
                self.meters.panel(ui);
            });
        }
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
        // In the Multitrack view the panel follows the session playhead through the Video track.
        let session_shot = if self.mtv.show {
            self.mtv.mt.as_ref().and_then(|m| {
                let secs =
                    if self.mtv.transport.is_playing() { self.mtv.transport.position() as f64 / f64::from(m.rate()) } else { m.playhead_seconds() };
                m.video_at(secs)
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
                egui::Panel::right("video").default_size(theme::metrics().video_panel_width).show(ui, |ui| v.ui(ui));
            }
        }
        if studio && self.show_metadata {
            egui::Panel::right("metadata").default_size(theme::metrics().metadata_panel_width).show(ui, |ui| self.metadata_panel(ui));
        }
        studio
    }
}
