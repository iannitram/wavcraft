//! Mouse-wheel zoom and scroll handling across Multitrack Editor zones.

use wavcraft_core::multitrack::Multitrack;

use crate::wheel;

use super::super::state::{MAX_ROW_H, MIN_ROW_H, MtView, header_w, row_h};

impl MtView {
    /// One frame's wheel over the Multitrack Editor, by zone (core `wheel`): the zones are the
    /// rects drawn on the last frame.
    pub(in super::super) fn handle_wheel(&mut self, ui: &egui::Ui) {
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
}
