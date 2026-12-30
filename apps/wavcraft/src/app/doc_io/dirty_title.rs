//! Document dirty tracking, window title updates, save entry point, and metadata toggle.

use crate::app::*;

impl WaveApp {
    /// Whether the current step differs from the one on disk.
    pub(in crate::app) fn unsaved(&self) -> bool {
        is_unsaved(&self.editor, &self.saved)
    }

    /// Send the window title when it has changed since the last one sent (a send asks for a repaint).
    pub(in crate::app) fn send_title(&mut self, ctx: &egui::Context) {
        let title = window_title(&path_name(&self.doc_path), self.unsaved(), self.editor.is_some());
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// Whether any open document has unsaved changes.
    pub(in crate::app) fn any_unsaved(&self) -> bool {
        self.unsaved() || self.docs.parked().iter().any(|s| is_unsaved(&s.editor, &s.saved))
    }

    /// File › Save: to the file's own path when it is a format a save writes (WAV, AIFF, FLAC),
    /// else as Save As. `to` skips the dialog (the control channel); the format follows its
    /// extension.
    pub(in crate::app) fn save(&mut self, ctx: &egui::Context, save_as: bool, to: Option<PathBuf>, then_close: bool) -> Result<(), String> {
        self.save_with(ctx, save_as, to, then_close, self.save_type, false)
    }

    /// Set whether metadata is written when saving.
    pub(in crate::app) fn set_include_meta(&mut self, on: bool) {
        self.include_meta = on;
        if let Err(e) = keep_include_meta(&mut self.settings, self.settings_path.as_deref(), on) {
            log::warn!(target: "wavcraft", "could not keep the save option: {e}");
        }
    }
}
