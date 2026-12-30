//! Opening the export dialog, starting exports, size estimates, and preset storage.

use crate::app::*;

impl WaveApp {
    /// Save As…: the export dialog first (format, sample type, AIFF kind, estimated size,
    /// presets); its button then runs the file dialog.
    pub(in crate::app) fn open_export_dialog(&mut self) {
        if self.editor.is_none() || self.saving.is_some() {
            return;
        }
        if !self.export_open {
            let state = self.editor.as_ref().map(|e| e.history.current().clone());
            let own = state.as_ref().and_then(|st| SaveFormat::from_file_format(st.source().format));
            let ty = self
                .save_type
                .or_else(|| state.as_ref().map(|st| KeptType::resolve(self.kept_type, st.source(), false)))
                .unwrap_or(SampleType::Int24);
            self.export_choice = ExportChoice { format: own.unwrap_or(self.export_choice.format), ty, aiff: self.aiff_kind }.fitted();
        }
        self.export_open = true;
    }

    /// The dialog's Save As button: save once with the choice. The dialog edits a copy
    /// (`export_choice`); the document's own save type is not touched, so cancelling the file
    /// dialog (or any failure) leaves later plain saves as they were.
    pub(in crate::app) fn export_go(&mut self, ctx: &egui::Context) -> Result<(), String> {
        let choice = self.export_choice;
        self.dialog_format = Some(choice.format);
        let kept = self.aiff_kind;
        self.aiff_kind = choice.aiff;
        self.save_dither = Some(self.export_dither);
        let r = self.save_with(ctx, true, None, false, Some(choice.ty), false);
        self.save_dither = None;
        self.aiff_kind = kept;
        r
    }

    /// Make the export choice the one saves use (the type and AIFF kind; the format follows the
    /// file name). Only the control channel's `SAVEOPTS set` and preset loads do this.
    pub(in crate::app) fn apply_export_choice(&mut self) {
        self.save_type = Some(self.export_choice.ty);
        self.aiff_kind = self.export_choice.aiff;
    }

    /// The estimated size of saving the open document with the export choice.
    pub(in crate::app) fn export_estimate(&mut self) -> Option<Result<SizeEstimate, String>> {
        let state = self.editor.as_ref()?.history.current().clone();
        let c = self.export_choice;
        let key = (c.format, c.ty, c.aiff, Arc::as_ptr(&state) as usize, self.mp3_bitrate, self.mp3_mono);
        if self.size_cache.as_ref().is_none_or(|(k, _)| *k != key) {
            let est = if c.format == SaveFormat::Mp3 {
                estimate_mp3_size(&state, Mp3Options { bitrate_kbps: self.mp3_bitrate, mono: self.mp3_mono })
            } else {
                estimate_size(&state, c.format, c.ty, c.aiff)
            }
            .map_err(|e| e.to_string());
            self.size_cache = Some((key, est));
        }
        self.size_cache.as_ref().map(|(_, e)| e.clone())
    }

    /// Keep the presets in their file; the message if that failed.
    pub(in crate::app) fn store_presets(&self) -> Result<(), String> {
        match &self.export_presets_path {
            Some(file) => self.export_presets.save(file).map_err(|e| format!("could not save the presets to {}: {e}", file.display())),
            None => Err("this system has no settings folder, so presets last until WavCraft closes".to_string()),
        }
    }
}
