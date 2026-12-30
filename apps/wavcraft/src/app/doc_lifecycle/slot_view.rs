//! Taking/putting document slots and carrying view/sync state across switches.

use crate::app::*;

impl WaveApp {
    /// Park the current document's fields (the window's are left empty).
    pub(in crate::app) fn take_slot(&mut self) -> DocSlot {
        // A play waiting for this document's edit does not follow the document to another one.
        self.play_after_edit = false;
        DocSlot {
            doc: self.doc.take(),
            editor: self.editor.take(),
            doc_path: std::mem::take(&mut self.doc_path),
            kept_type: self.kept_type.take(),
            doc_id: self.doc_id,
            saved: self.saved.take(),
            view: self.view,
            selection: self.selection,
            rebuilding: self.rebuilding.take(),
            tempo: std::mem::take(&mut self.tempo),
            include_meta: self.include_meta,
        }
    }

    /// What the current document shows (for carrying it over to another).
    pub(in crate::app) fn doc_view(&self) -> Option<DocView> {
        let doc = self.editor.as_ref()?.history.current();
        Some(DocView { view: self.view, selection: self.selection, sample_rate: doc.sample_rate(), frames: doc.len_frames() as usize })
    }

    /// After a switch: the new current document takes over what the View options ask for
    /// (selection, zoom and scroll, cursor) from the one just left, by time.
    pub(in crate::app) fn carry_view_over(&mut self, from: Option<DocView>) {
        let sync = self.settings.sync;
        let (Some(from), Some(to)) = (from, self.doc_view()) else { return };
        if sync.any() {
            (self.view, self.selection) = wavcraft_core::carry_over(&from, &to, sync, self.editor_width.max(1.0));
        }
    }

    /// The sync options that are on, for `STATE` (`selection,zoom,playhead` or `-`).
    pub(in crate::app) fn sync_text(&self) -> String {
        let s = self.settings.sync;
        let on: Vec<&str> =
            [(s.selection, "selection"), (s.zoom, "zoom"), (s.playhead, "playhead")].iter().filter(|(b, _)| *b).map(|(_, n)| *n).collect();
        if on.is_empty() { "-".to_string() } else { on.join(",") }
    }

    /// Toggle a View › Synchronise option and keep it in the settings file.
    pub(in crate::app) fn toggle_sync(&mut self, id: ActionId) {
        let sync = &mut self.settings.sync;
        match id {
            ActionId::ViewSyncSelection => sync.selection = !sync.selection,
            ActionId::ViewSyncZoom => sync.zoom = !sync.zoom,
            _ => sync.playhead = !sync.playhead,
        }
        if let Some(file) = &self.settings_path
            && let Err(e) = self.settings.save(file)
        {
            log::warn!(target: "wavcraft", "could not save the setting to {}: {e}", file.display());
        }
    }

    /// Make a parked document the current one.
    pub(in crate::app) fn put_slot(&mut self, s: DocSlot) {
        self.halt_play();
        (self.doc, self.editor, self.doc_path, self.doc_id) = (s.doc, s.editor, s.doc_path, s.doc_id);
        (self.saved, self.view, self.selection, self.rebuilding) = (s.saved, s.view, s.selection, s.rebuilding);
        (self.tempo, self.include_meta, self.kept_type) = (s.tempo, s.include_meta, s.kept_type);
        self.set_audio(self.doc.as_ref().map(|d| d.state.clone()));
        // The per-file panels and pictures of the document left are not carried to this one.
        self.stats.forget();
        self.drop_video();
        self.stop_effect_preview();
        self.effect_dialog = None;
        self.previewing = false;
        self.freq.reset();
        self.playlist_ui.reset();
        self.meters.new_file();
        self.matcher.new_file();
        self.generation += 1;
        self.spectrum = None;
        self.edit_picture = Default::default();
    }
}
