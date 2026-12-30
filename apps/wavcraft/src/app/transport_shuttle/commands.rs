//! Shortcut command dispatch, effect dialog launch, and file/selection helpers.

use crate::app::*;

impl WaveApp {
    /// The Noise Reduction dialog's Select Entire File: select every frame; the dialog stays open.
    pub(in crate::app) fn select_entire_file(&mut self) {
        let frames = self.doc.as_ref().map_or(0, Document::frames);
        self.selection = crate::noise_reduction_ui::select_entire_file(frames);
    }

    /// The selection as a frame range (`start == end` is just the cursor).
    pub(in crate::app) fn selection_range(&self) -> Range<u64> {
        self.selection.start() as u64..self.selection.end() as u64
    }

    /// Run what a shortcut is bound to (a key press or the control channel's `KEY`). Returns
    /// whether the document changed.
    pub(in crate::app) fn run_command(&mut self, command: Command, ctx: &egui::Context) -> Result<bool, String> {
        match command {
            Command::Action(id) => self.run_action(id, ctx),
            Command::Save => {
                if self.mtv.show && self.mtv.mt.is_some() {
                    self.mtv.save_session_dialog(false);
                    Ok(false)
                } else {
                    self.save(ctx, false, None, false).map(|()| false)
                }
            }
            // Save As opens the export dialog (format, sample type, AIFF kind, size, presets).
            Command::SaveAs => {
                self.open_export_dialog();
                Ok(false)
            }
            Command::PlayStop => {
                if self.mtv.show {
                    self.mtv.toggle_play();
                } else {
                    self.toggle_play();
                }
                Ok(false)
            }
            Command::Open => {
                self.pick_file(ctx);
                Ok(false)
            }
            Command::Close => self.close_doc().map(|()| false),
            // f96: Alt+Shift+1..9 switch to the nth workspace, in menu order.
            Command::Workspace(n) => {
                let name = self.workspaces.nth(usize::from(n)).ok_or_else(|| format!("there is no workspace {n}"))?;
                self.workspace_command(&format!("switch {name}")).map(|()| false)
            }
            // Process › Noise Reduction…: the dialog only; OK in it runs the effect.
            Command::NoiseReductionDialog => {
                let i = wavcraft_core::effects::all()
                    .iter()
                    .position(|e| e.id() == "noise_reduction")
                    .ok_or_else(|| "Noise Reduction is not available".to_string())?;
                let i = u16::try_from(i).map_err(|_| "Noise Reduction is not available".to_string())?;
                let sel = self.selection_range();
                let Some(editor) = self.editor.as_ref() else { return Err("no file is open".to_string()) };
                if !editor.enabled(ActionId::Effect(i), &sel) || self.saving.is_some() || self.running.is_some() {
                    return Err("Noise Reduction is not available now".to_string());
                }
                self.open_effect_dialog(i);
                Ok(false)
            }
        }
    }

    /// Open the dialog for the effect at `i` in `effects::all()`, from the settings it last ran
    /// with when it was the last command, else from the defaults.
    pub(in crate::app) fn open_effect_dialog(&mut self, i: u16) {
        let last = self.editor.as_ref().and_then(|e| match &e.last {
            Some(Repeat::Effect(j, p)) if *j == i => Some(p.clone()),
            _ => None,
        });
        self.stop_effect_preview();
        self.effect_dialog = EffectDialog::new(i, last);
    }

    /// The open file's name without its folder and extension, for the names of files made from it.
    pub(in crate::app) fn base_name(&self) -> String {
        self.doc_path.file_stem().map_or_else(|| "Untitled".to_string(), |s| s.to_string_lossy().into_owned())
    }
}
