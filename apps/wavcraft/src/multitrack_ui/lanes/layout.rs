//! Multitrack timeline empty-session prompt and per-frame viewport metric calculations.

use wavcraft_core::multitrack::Multitrack;

use crate::theme;

use super::super::state::{FrameMetrics, MtView, header_w};

impl MtView {
    /// Render the empty-state prompt offering quick creation or opening of a Multitrack session.
    pub(super) fn draw_empty_session(&mut self, ui: &mut egui::Ui) {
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

    /// Compute and clamp per-frame timeline width, scroll bounds, and playhead metrics.
    pub(super) fn compute_frame_metrics(&mut self, ui: &egui::Ui, mt: &Multitrack, total_secs: f64, snap_enabled: bool) -> FrameMetrics {
        let avail_w = ui.available_width().max(header_w() + 120.0);
        let avail_lane_w = (avail_w - header_w()).max(120.0);
        self.last_lane_width = avail_lane_w;

        let content_w = (total_secs as f32 * self.px_per_sec).max(avail_lane_w);
        let max_scroll_x = (content_w - avail_lane_w).max(0.0);
        self.scroll_x = self.scroll_x.clamp(0.0, max_scroll_x);

        FrameMetrics {
            avail_w,
            avail_lane_w,
            content_w,
            max_scroll_x,
            rate_hz: f64::from(mt.rate().max(1)),
            pps: self.px_per_sec.max(1.0),
            scroll_x: self.scroll_x,
            ph_samples: if self.transport.is_playing() { self.transport.position() } else { mt.session.edit.playhead },
            snap_enabled,
        }
    }
}
