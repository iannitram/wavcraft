//! Per-frame pre-draw polling, recording dialogs, quit prompts, and keyboard dispatch.

use crate::app::*;

impl WaveApp {
    /// Polls background checks, applies look, handles recording close/dialog, and quit prompts.
    pub(in crate::app) fn frame_ui_pre(&mut self, ctx: &egui::Context) {
        begin_escape(ctx, self.shortcut_dialog.as_ref().is_some_and(|d| d.capturing()));
        self.check_run.poll();
        self.expire_refusal();
        self.apply_look(ctx);
        // A delete question answers Escape first.
        self.delete_escape(ctx);
        // Before anything reads the keys: an open menu takes its own.
        crate::menu_keys::before_draw(ctx);
        if self.rec.is_active() {
            // Closing the window ends the take cleanly; a kill is covered by the header.
            if ctx.input(|i| i.viewport().close_requested()) && !self.quit_keeps_take() {
                self.finish_recording(false, ctx);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        self.rec.recordings_folder = self.settings.recordings_folder.clone();
        if let Some(fmt) = self.rec.dialog(ctx, self.editor.is_some()) {
            // Errors show in the status bar.
            match self.rec.dialog_mode {
                Some(mode) if self.editor.is_some() => {
                    let _ = self.start_recording_into(fmt, mode, self.rec.dialog_target, DEFAULT_PREROLL_MS);
                }
                _ => {
                    let _ = self.start_recording(fmt);
                }
            }
        }
        // Running work is asked about first; the unsaved prompts wait for that answer.
        self.quit_prompts(ctx);
        claim_escape(ctx);
    }

    /// Runs post-prompt windows, menu-aware keyboard dispatch, JKL shuttle, and Shift reset.
    pub(in crate::app) fn frame_ui_keys(&mut self, ctx: &egui::Context) {
        self.export_window(ctx);
        self.transcript_confirm_window(ctx);
        // An open menu keeps the keys: none of them reaches the file behind it.
        let menu_open = menu_scroll::holds_keys(ctx);
        if !menu_open {
            self.selection_keys(ctx);
        }
        // Up and Down belong to the History panel while one of its rows has focus (before the
        // action table gets them: there they pick the left or right channel).
        if self.history_focus && !menu_open && self.saving.is_none() && self.running.is_none() {
            let (up, down) =
                ctx.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, Key::ArrowUp), i.consume_key(egui::Modifiers::NONE, Key::ArrowDown)));
            if let Some(to) = (up || down).then(|| self.history_arrow(down, ctx)).flatten() {
                self.history_refocus = Some(to);
            }
        }
        let typing = ctx.egui_wants_keyboard_input() || self.float_typing || self.float_other_focus;
        // Shift+Space: record now (C031); while recording it stops the take.
        if !typing && !menu_open && consume_record_now(ctx) {
            self.record_now(ctx);
        }
        // While the shortcuts dialog waits for a chord, or its search box has the keyboard, keys
        // are not commands (f46).
        let keys_for_dialog =
            self.shortcut_dialog.as_ref().is_some_and(|d| d.capturing()) || (self.shortcut_dialog.is_some() && ctx.egui_wants_keyboard_input());
        let pressed = if keys_for_dialog || menu_open {
            Vec::new()
        } else if self.float_other_focus {
            pressed_commands_with_focus(ctx, &self.keymap, self.float_typing, true)
        } else {
            pressed_commands(ctx, &self.keymap, self.float_typing)
        };
        for command in pressed {
            if let Err(e) = self.run_command(command, ctx) {
                // A key that can't act now (no file open, a save running) is not an error to show,
                // except a failed save, which the old key handler reported, and a refused Close.
                if matches!(command, Command::Save | Command::SaveAs) || (command == Command::Close && self.editor.is_some()) {
                    self.error = Some(e);
                }
            }
        }
        // The JKL shuttle (f36): J plays backward, K stops, L plays forward; K held with J or L crawls.
        if !typing {
            let (j_down, l_down) = ctx.input(|i| (i.key_down(Key::J), i.key_down(Key::L)));
            let nudge = self.transport.shuttle.nudge;
            if nudge != 0 && !self.hold.ctl_nudge && !(if nudge > 0 { l_down } else { j_down }) {
                self.release_nudge();
            }
        }
        if !menu_open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Comma)) {
            self.open_preferences();
        }
        // Shift held as the window comes up: reset the preferences (once).
        if self.shift_frames > 0 {
            self.shift_frames -= 1;
            if ctx.input(|i| i.modifiers.shift) {
                self.shift_frames = 0;
                if let Err(e) = self.reset_preferences() {
                    self.error = Some(e);
                }
            }
        }
    }
}
