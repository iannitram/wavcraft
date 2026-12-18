//! Keyboard shortcut dispatch and post-frame deferred action application for Multitrack lanes.

use wavcraft_core::multitrack::Multitrack;

use crate::mt_rack::MtRackMode;

use super::super::menu::{self, MtCmd, MtMarkerKind, MtRequest};
use super::super::state::{FrameActions, MtTool, MtView, note};

impl MtView {
    /// Handle Multitrack tool-switch and command keyboard shortcuts when text input is not focused.
    pub(super) fn handle_shortcuts(&mut self, ui: &egui::Ui, ctx: &egui::Context) -> Option<MtCmd> {
        if ctx.egui_wants_keyboard_input() {
            return None;
        }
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
            Some(MtCmd::SplitAll)
        } else if split {
            Some(MtCmd::Split)
        } else if ripple {
            Some(MtCmd::RippleClips)
        } else if gain_key {
            Some(MtCmd::InlineClipGain)
        } else if nudge_l {
            Some(MtCmd::NudgeLeft)
        } else if nudge_r {
            Some(MtCmd::NudgeRight)
        } else if cd_marker {
            Some(MtCmd::AddMarker(MtMarkerKind::CdTrack))
        } else {
            None
        }
    }

    /// Apply deferred track routing, removal, undo cleanup, FX rack focus, and error messages.
    pub(super) fn apply_frame_actions(&mut self, mt: &mut Multitrack, mut actions: FrameActions) -> Option<MtCmd> {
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
