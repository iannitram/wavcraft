//! Transcript export text formatting and file writing.

use crate::app::*;

impl WaveApp {
    /// The open document's transcript as plain text (`srt` false) or SubRip subtitles (L5.6),
    /// or why there is none to export.
    pub(in crate::app) fn transcript_export_text(&self, srt: bool) -> Result<String, String> {
        let Some(editor) = self.editor.as_ref() else { return Err("no file is open".to_string()) };
        let Some(t) = editor.history.current().transcript() else { return Err("the document has no transcript".to_string()) };
        Ok(if srt { wavcraft_core::transcript::export::srt(t) } else { wavcraft_core::transcript::export::plain_text(t) })
    }

    /// Write `text` to `path` atomically (L5.6): a fresh temporary file renamed over the target,
    /// so a failure leaves the target as it was. The failure is logged and returned for the status
    /// line or the control channel.
    pub(in crate::app) fn write_transcript_export(&self, path: &Path, text: &str) -> Result<(), String> {
        write_file_atomic(path, text.as_bytes(), false).map_err(|e| {
            let why = format!("could not write {}: {e}", path.display());
            log::warn!(target: "wavcraft", "{why}");
            why
        })
    }

    /// The two transcript export actions (L5.6): a save dialog named for the document, then an
    /// atomic write of the transcript as text or SRT. Cancelling the dialog changes nothing.
    pub(in crate::app) fn export_transcript(&mut self, srt: bool) -> Result<(), String> {
        let text = self.transcript_export_text(srt)?;
        let stem = self.doc_path.file_stem().map_or_else(|| "transcript".to_string(), |s| s.to_string_lossy().into_owned());
        let (name, filter, ext) = if srt { (format!("{stem}.srt"), "SubRip subtitles", "srt") } else { (format!("{stem}.txt"), "Text", "txt") };
        let mut dialog = rfd::FileDialog::new().set_file_name(name).add_filter(filter, &[ext]);
        if let Some(dir) = self.doc_path.parent().filter(|d| !d.as_os_str().is_empty()) {
            dialog = dialog.set_directory(dir);
        }
        let Some(path) = dialog.save_file() else { return Ok(()) };
        self.write_transcript_export(&path, &text).inspect_err(|e| self.error = Some(e.clone()))
    }
}
