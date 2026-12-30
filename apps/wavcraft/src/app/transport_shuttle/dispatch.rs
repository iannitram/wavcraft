//! Top-level action table dispatcher for editor, transcript, check, and window actions.

use crate::app::*;

impl WaveApp {
    /// Run an action from the table on the open file (menu, key or control channel). Returns
    /// whether the document changed.
    pub(in crate::app) fn run_action(&mut self, id: ActionId, ctx: &egui::Context) -> Result<bool, String> {
        // In the Multitrack Editor, Edit's commands (Undo, Cut, Paste, Delete, Select All…) and the
        // Time Selection tool act on the session, not on the file in the Waveform Editor.
        if self.mtv.show && self.mtv.mt.is_some() && self.mtv.run_action(id, self.doc.as_ref()) {
            return Ok(false);
        }
        if id == ActionId::TranscriptRun {
            let Some(editor) = self.editor.as_ref() else { return Err("no file is open".to_string()) };
            if crate::transcript_run::needs_model_download() {
                self.transcript_confirm = Some(true);
                return Ok(false);
            }
            self.transcript_run.start(editor.history.current().clone(), self.doc_id, editor.history.current_id(), ctx);
            return Ok(false);
        }
        if id == ActionId::EpisodeCheck {
            let Some(state) = self.editor.as_ref().map(|e| e.history.current().clone()) else { return Err("no file is open".to_string()) };
            self.check_run.start(state, ctx);
            self.check_run.doc = self.doc_id;
            self.sync_ab();
            return Ok(false);
        }
        if matches!(id, ActionId::CheckNext | ActionId::CheckPrev) {
            return self.goto_finding(id == ActionId::CheckNext);
        }
        if id == ActionId::ToggleMatchPanel {
            let shown = !self.panels.is_shown("match");
            self.set_panel("match", shown);
            return Ok(false);
        }
        // Backtick: maximise the panel under the pointer, or restore the maximised one (I3.5).
        if id == ActionId::WindowMaximizePanel {
            if self.layout.maximized(&self.panels).is_some() {
                self.layout.restore();
            } else if let Some(id) = self.hover {
                self.layout.toggle_maximize(id);
            }
            return Ok(false);
        }
        // The snapping switches are settings: they flip with no file open too.
        if self.editor.is_none() && actions::snap_flag_value(&self.settings.snap, id).is_some() {
            self.toggle_snap_menu(id);
            return Ok(false);
        }
        if self.saving.is_some() {
            return Err("wait for the save to finish".to_string());
        }
        if self.running.is_some() {
            return Err("wait for the background job to finish, or cancel it".to_string());
        }
        if let Some(why) = self.edit_lock() {
            return Err(why.to_string());
        }
        if matches!(id, ActionId::CopyToNew | ActionId::PasteToNew | ActionId::CloseAll | ActionId::SaveAll) {
            return self.run_doc_action(id, ctx, true).inspect_err(|e| self.error = Some(e.clone()));
        }
        if actions::action(id).kind == Kind::Window {
            return self.run_window_action(id, ctx);
        }
        let mut sel = self.selection_range();
        // Add Marker during play keeps the selection the user made: only the marker moves to the playhead.
        let keeps_selection = id == ActionId::MarkerAdd && self.player.is_playing();
        // Markers go where play is, when it is playing (a point at the playhead).
        if matches!(id, ActionId::MarkerAdd | ActionId::MarkerNext | ActionId::MarkerPrev) && self.player.is_playing() {
            let at = self.player.position() as u64;
            // f53: Previous Marker steps back past a marker the playhead has only just passed.
            let from =
                if id == ActionId::MarkerPrev { transport::prev_search_from(at, self.doc.as_ref().map_or(0, Document::sample_rate)) } else { at };
            sel = from..from;
        }
        if id == ActionId::Paste {
            self.take_system_clipboard();
        }
        // C4.4 & C4.7: parameterless Effects menu / ACTION effect.* runs also respect a live spectral selection.
        if let ActionId::Effect(i) = id
            && (self.live_lasso().is_some() || self.spectral().is_some())
            && let Some(effect) = wavcraft_core::effects::all().get(usize::from(i))
        {
            let defaults: Vec<f64> = effect.parameters().iter().map(|p| p.default).collect();
            return self.run_effect(i, defaults, ctx);
        }
        let Some(editor) = self.editor.as_mut() else { return Err("no file is open".to_string()) };
        let began = Instant::now();
        let outcome = editor.run(id, sel);
        let snap = editor.snap;
        match outcome {
            Ok(mut out) => {
                if matches!(id, ActionId::Copy | ActionId::Cut)
                    && let Some(clip) = editor.clipboard()
                    && let Err(why) = self.os_clipboard.publish(clip)
                {
                    log::info!(target: "wavcraft", "not on the system clipboard: {why}");
                    out.message = Some(format!("Copied to clipboard {} only: {why}", editor.current_clipboard + 1));
                }
                self.keep_snap(snap);
                if out.doc_changed {
                    self.last_op = Some((actions::action(id).menu.to_string(), began.elapsed()));
                }
                if !keeps_selection {
                    self.selection = Selection { anchor: out.selection.start as usize, head: out.selection.end as usize };
                }
                if matches!(id, ActionId::CursorToStart | ActionId::CursorToEnd | ActionId::MarkerNext | ActionId::MarkerPrev) {
                    // A marker jump during play carries the play on from the marker (#1186); otherwise play stops.
                    let carried = matches!(id, ActionId::MarkerNext | ActionId::MarkerPrev) && self.carry_play_to(out.selection.start as f64);
                    if !carried {
                        self.halt_play();
                    }
                    let frames = self.doc.as_ref().map_or(0, Document::frames);
                    self.view.reveal(self.selection.start() as f64, self.editor_width, frames);
                }
                self.error = None;
                self.notice = out.message;
                if out.doc_changed {
                    self.rebuild(ctx);
                }
                Ok(out.doc_changed)
            }
            Err(e) => {
                let why = format!("{}: {e}", actions::action(id).menu);
                log::warn!(target: "wavcraft", "{why}");
                self.error = Some(why.clone());
                Err(why)
            }
        }
    }
}
