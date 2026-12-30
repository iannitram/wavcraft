//! Files panel column persistence, recent requests, document tab strip, file dialog, and listing formatter.

use crate::app::*;

impl WaveApp {
    /// Show these columns, and keep the choice for the next run.
    pub(in crate::app) fn set_columns(&mut self, cols: Vec<files::Col>) {
        if let Err(e) = files::save_columns(&cols) {
            log::warn!(target: "wavcraft", "could not save the Files panel columns: {e}");
        }
        self.files.columns = cols;
    }

    /// `RECENT …` from the control channel.
    pub(in crate::app) fn recent_request(&mut self, rest: &str) -> String {
        let mut words = rest.split_whitespace();
        match words.next().map(str::to_ascii_lowercase).as_deref() {
            None => {
                let mut out = format!("OK count={}", self.recent.paths().len());
                for (i, p) in self.recent.paths().iter().enumerate() {
                    out.push_str(&format!(" | {i} exists={} path={}", u8::from(p.is_file()), p.display()));
                }
                out
            }
            Some("open") => match words.next().and_then(|w| w.parse::<usize>().ok()) {
                Some(i) => match self.open_recent(i) {
                    Ok(p) => format!("OK opening {}", p.display()),
                    Err(e) => {
                        self.error = Some(e.clone());
                        format!("ERR {e}")
                    }
                },
                None => "ERR RECENT open <i>, from RECENT".to_string(),
            },
            Some("clear") => {
                self.recent.clear();
                self.save_recent();
                "OK count=0".to_string()
            }
            _ => "ERR RECENT [open <i> | clear]".to_string(),
        }
    }

    /// The tab strip above the editor, when more than one document is open.
    pub(in crate::app) fn doc_tabs(&mut self, ui: &mut egui::Ui) {
        let (n, cur, mut go) = (self.docs.len(self.editor.is_some()), self.docs.current(), None);
        ui.horizontal_wrapped(|ui| {
            for i in 0..n {
                let (name, unsaved, _) = self.doc_info(i);
                let label = if unsaved { format!("*{name}") } else { name };
                if ui.selectable_label(i == cur, label).clicked() && i != cur {
                    go = Some(i);
                }
            }
        });
        if let Some(i) = go
            && let Err(e) = self.switch_doc(i)
        {
            self.error = Some(e);
        }
    }

    /// Build the audio file picker dialog with supported format filters.
    pub(in crate::app) fn audio_dialog() -> rfd::FileDialog {
        let mut dlg = rfd::FileDialog::new();
        if v1::offered(Feature::Multitrack) {
            dlg = dlg
                .add_filter(
                    "Audio & Sessions",
                    &["wav", "wave", "bwf", "aif", "aiff", "flac", "mp3", "ogg", "m4a", "mp4", "mov", "caf", "w64", "au", "snd", "sesx", "wcsession"],
                )
                .add_filter("Multitrack Sessions", &["sesx", "wcsession"]);
        }
        dlg.add_filter("Audio", &["wav", "wave", "bwf", "aif", "aiff", "flac", "mp3", "ogg", "m4a", "mp4", "mov", "caf", "w64", "au", "snd"])
    }

    /// Format the current Files panel listing response for the control channel.
    pub(in crate::app) fn files_listing(&mut self) -> String {
        self.refresh_meta();
        let rows = self.file_rows();
        let shown = self.files.arrange(&rows);
        let mut out = format!(
            "OK count={} total={} current={} sort={} filter={:?} columns={}",
            shown.len(),
            rows.len(),
            self.docs.current(),
            self.files.sort_text(),
            self.files.filter.trim(),
            files::columns_text(&self.files.columns)
        );
        let mut i = 0;
        for line in self.files.lines(&rows) {
            let r = match line {
                files::Line::File(r) => r,
                files::Line::Channel { row, ch } => {
                    // Under its file: `<file row>.<channel>`, channels counted from 0.
                    out.push_str(&format!(
                        " | {}.{ch} channel label={} active={}",
                        i - 1,
                        files::channel_label(row.channels, ch),
                        u8::from(row.channel_active(ch))
                    ));
                    continue;
                }
            };
            out.push_str(&format!(
                " | {i} doc={} current={} unsaved={} frames={} rate={} ch={} bits={} format={} imported={} expanded={} size={} name={} path={}",
                r.doc,
                u8::from(!r.imported && r.doc == self.docs.current()),
                u8::from(r.unsaved),
                r.frames,
                r.rate,
                r.channels,
                r.bits,
                r.format,
                u8::from(r.imported),
                u8::from(self.files.is_expanded(r)),
                r.size,
                r.name,
                r.path
            ));
            // Last, and only when there is one: a title can hold spaces.
            if !r.title.is_empty() {
                out.push_str(&format!(" title={}", r.title));
            }
            i += 1;
        }
        out
    }
}
