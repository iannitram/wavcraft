//! Track header entry point, resize handle, and mixer commit.

mod name_row;

use egui::{Rect, Sense, pos2, vec2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{BusId, ChannelFormat};

use crate::mt_rack::active_insert_summary;
use crate::theme;

use super::super::menu;
use super::super::state::{FrameActions, HEADER_ROW_H, HeaderTab, MAX_ROW_H, MIN_ROW_H, MtView, note};
use super::super::transport::t_armed;
use super::{TrackHeaderEdits, TrackHeaderInfo};

impl MtView {
    /// Draw one pinned track header (rows 1–4 + bottom resize handle) and apply mixer/arm edits.
    /// Returns the updated `mute` state so clip rendering reflects track muting immediately.
    pub(in super::super) fn draw_track_header(
        &mut self,
        ui: &mut egui::Ui,
        mt: &mut Multitrack,
        info: &TrackHeaderInfo,
        buses: &[(BusId, String)],
        actions: &mut FrameActions,
    ) -> bool {
        let id = info.id;
        let is_bus = info.is_bus;
        let mut edits = TrackHeaderEdits {
            mute: info.orig_mute,
            solo: info.orig_solo,
            vol: info.orig_vol,
            mon: info.orig_mon,
            pan: info.orig_pan,
            pan_changed: false,
            arm: info.orig_arm,
        };
        let fx_summary = active_insert_summary(mt, id);

        // Pinned Track Header:
        // Row 1: Track Name + square M (green) / S (amber) / R (red) / I (accent input monitor)
        // Row 2: Vol (dB) + Pan + format badge + menu
        // Row 3: Mode-specific I/O routing or fx summary
        // Row 4: Read automation toggle
        let mut h = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(info.header.shrink2(vec2(theme::metrics().space_m, theme::metrics().space_s)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        h.spacing_mut().item_spacing = vec2(theme::metrics().space_3, theme::metrics().space_3);
        self.draw_name_and_toggles_row(&mut h, mt, info, &mut edits, actions);

        let header_rows = ((info.row_h - 8.0 + 3.0) / HEADER_ROW_H).floor() as usize;
        if header_rows >= 2 {
            self.draw_vol_pan_row(&mut h, mt, info, &mut edits, actions);
        }
        if header_rows >= 3 {
            match self.header_tab {
                HeaderTab::Io => self.draw_io_row(&mut h, info, buses, &mut edits.arm, actions),
                HeaderTab::Fx => self.draw_fx_row(&mut h, info, fx_summary, actions),
            }
        }
        if self.header_tab == HeaderTab::Io && header_rows >= 4 {
            self.draw_automation_read_row(&mut h, id);
        }

        // Drag bottom edge of track header to resize track height.
        let resize_strip =
            Rect::from_min_max(pos2(info.header.left(), info.header.bottom() - 4.0), pos2(info.header.right(), info.header.bottom() + 2.0));
        let resize_resp =
            ui.interact(resize_strip, ui.id().with(("track_resize", id.0)), Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical);
        if resize_resp.dragged() {
            let next_h = (info.row_h + resize_resp.drag_delta().y).clamp(MIN_ROW_H, MAX_ROW_H);
            self.track_heights.insert(id, next_h);
        }

        // Checkpoint toggle changes on track header controls.
        if edits.mute != info.orig_mute || edits.solo != info.orig_solo || edits.mon != info.orig_mon || (!is_bus && edits.arm != info.orig_arm) {
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
        }
        let _ = (mt.set_mute(id, edits.mute), mt.set_solo(id, edits.solo), mt.set_volume_db(id, edits.vol), mt.set_input_monitor(id, edits.mon));
        if edits.pan_changed
            && let Some(tr) = mt.session.track_mut(id)
        {
            tr.mixer.pan = match tr.format {
                ChannelFormat::Stereo => {
                    if edits.pan < 0.0 {
                        vec![-1.0, (1.0 + 2.0 * edits.pan).clamp(-1.0, 1.0)]
                    } else {
                        vec![(-1.0 + 2.0 * edits.pan).clamp(-1.0, 1.0), 1.0]
                    }
                }
                _ => vec![edits.pan.clamp(-1.0, 1.0); tr.mixer.pan.len().max(1)],
            };
        }
        if !is_bus && edits.arm != t_armed(mt, id) {
            note(&mut actions.failure, if edits.arm { mt.arm_track(id, Some(self.arm_input)) } else { mt.disarm_track(id) });
        }
        edits.mute
    }
}
