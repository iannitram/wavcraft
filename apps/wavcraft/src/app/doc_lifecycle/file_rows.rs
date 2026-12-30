//! Files panel rows, metadata refresh, channel selection, and file reveal.

use crate::app::*;

impl WaveApp {
    /// The Files panel's rows, one per open document, in the order opened.
    pub(in crate::app) fn file_rows(&self) -> Vec<files::Row> {
        let open = self.docs.len(self.editor.is_some());
        let imported = self.imports.iter().enumerate().map(|(k, imp)| files::Row {
            doc: open + k,
            name: path_name(&imp.path),
            unsaved: false,
            frames: imp.info.frames,
            rate: imp.info.sample_rate,
            channels: usize::from(imp.info.channels),
            bits: bits_text(imp.info.sample_format).to_string(),
            format: format!("{:?}", imp.info.format),
            path: imp.path.to_string_lossy().into_owned(),
            title: imp.info.title.clone(),
            size: imp.info.file_bytes,
            imported: true,
            mask: u64::MAX,
        });
        (0..open)
            .filter_map(|i| {
                let (path, editor, unsaved) = match self.docs.locate(i) {
                    Where::Current => (&self.doc_path, &self.editor, self.unsaved()),
                    Where::Parked(p) => {
                        let s = self.docs.parked().get(p)?;
                        (&s.doc_path, &s.editor, is_unsaved(&s.editor, &s.saved))
                    }
                };
                let state = editor.as_ref()?.history.current();
                let src = state.source();
                let meta = self.meta.get(path).cloned().unwrap_or_default();
                Some(files::Row {
                    doc: i,
                    name: path_name(path),
                    unsaved,
                    frames: state.len_frames(),
                    rate: state.sample_rate(),
                    channels: state.channel_count(),
                    bits: bits_text(src.sample_format).to_string(),
                    format: format!("{:?}", src.format),
                    path: path.to_string_lossy().into_owned(),
                    title: meta.title,
                    size: meta.size,
                    imported: false,
                    mask: editor.as_ref()?.channels.within(state.channel_count()).bits(),
                })
            })
            .chain(imported)
            .collect()
    }

    /// Read the header details of any open document's file not yet in the cache.
    pub(in crate::app) fn refresh_meta(&mut self) {
        let paths: Vec<PathBuf> = std::iter::once(self.doc_path.clone()).chain(self.docs.parked().iter().map(|s| s.doc_path.clone())).collect();
        for p in paths {
            if p.as_os_str().is_empty() || self.meta.contains_key(&p) {
                continue;
            }
            let m = probe::probe(&p).map(|i| Meta { title: i.title, size: i.file_bytes }).unwrap_or_default();
            self.meta.insert(p, m);
        }
    }

    /// The document the shown row `i` stands for (rows are sorted and filtered).
    pub(in crate::app) fn file_row_doc(&self, i: usize) -> Result<usize, String> {
        let rows = self.file_rows();
        self.files
            .arrange(&rows)
            .get(i)
            .map(|r| r.doc)
            .ok_or_else(|| format!("no row {i} (the table shows {} rows)", self.files.arrange(&rows).len()))
    }

    /// Make only channel `ch` of open document `doc` the one edits act on (the document is made current).
    pub(in crate::app) fn select_channel(&mut self, doc: usize, ch: usize) -> Result<(), String> {
        let channels = self.file_rows().into_iter().find(|r| r.doc == doc && !r.imported).map(|r| r.channels).ok_or("open the file first")?;
        if ch >= channels {
            return Err(format!("the file has {channels} channels, not a channel {ch}"));
        }
        self.switch_doc(doc)?;
        if let Some(e) = self.editor.as_mut() {
            e.channels = wavcraft_core::ChannelMask::only(ch);
        }
        Ok(())
    }

    /// Reveal a document's file in the system file manager (Linux: its folder).
    pub(in crate::app) fn reveal_file(&self, doc: usize) -> Result<(), String> {
        let path = self.file_rows().into_iter().find(|r| r.doc == doc).map(|r| r.path).unwrap_or_default();
        let (prog, args) = files::reveal_command(std::env::consts::OS, &path).ok_or("this document has no file yet: Save As first")?;
        std::process::Command::new(&prog).args(&args).spawn().map(drop).map_err(|e| format!("could not run {prog}: {e}"))
    }
}
