//! Multitrack requests, inserting files, and opening multiple files.

use crate::app::*;

impl WaveApp {
    /// What a Multitrack menu or track header asked the app for (mixdown, reveal in Files panel,
    /// focus Effects Rack, insert open document, or edit a Clip Effects Rack slot).
    pub(in crate::app) fn take_mt_request(&mut self, ctx: &egui::Context) {
        let Some(req) = self.mtv.request.take() else { return };
        match req {
            MtRequest::Mixdown { selected_only, range, export } => {
                let norm = self.mtv.mix_normalize.then_some(-1.0);
                match self.start_mixdown_range(selected_only, range, norm, ctx) {
                    Ok(()) => (self.wave_after_open, self.export_after_open) = (true, export),
                    Err(e) => self.error = Some(e),
                }
            }
            MtRequest::RevealInFiles(key) => {
                self.workbench_left_top = WorkbenchLeftTop::Files;
                self.set_panel("files", true);
                let path = PathBuf::from(&key);
                if path.is_file() {
                    let _ = self.import_file(path);
                }
                if !self.files.filter.is_empty() && !key.to_ascii_lowercase().contains(&self.files.filter.to_ascii_lowercase()) {
                    self.files.filter.clear();
                }
                self.files_reveal_highlight = Some(key);
            }
            MtRequest::FocusEffectsRack => {
                self.workbench_left_bottom = WorkbenchLeftBottom::Rack;
                self.set_panel("rack", true);
            }
            MtRequest::InsertOpenDoc { doc_idx, track, at_secs } => {
                let doc = match self.docs.locate(doc_idx) {
                    Where::Current => self.doc.clone(),
                    Where::Parked(p) => self.docs.parked().get(p).and_then(|s| s.doc.clone()),
                };
                if let Some(d) = doc
                    && let Err(e) = self.mtv.insert_document_at(&d, Some((track, at_secs)))
                {
                    self.error = Some(e);
                }
            }
            MtRequest::OpenClipRackSlot(slot) => {
                self.stop_effect_preview();
                self.effect_dialog = self.mtv.clip_rack_dialog_for(slot);
            }
        }
    }

    /// Snapshot of all open and imported files for Multitrack's `Insert > Files` submenu.
    pub(in crate::app) fn mt_open_file_entries(&self) -> Vec<OpenFileEntry> {
        self.file_rows()
            .into_iter()
            .map(|r| OpenFileEntry {
                name: r.name,
                path: (!r.path.is_empty()).then(|| PathBuf::from(r.path)),
                doc_idx: (!r.imported).then_some(r.doc),
            })
            .collect()
    }

    /// Insert › Audio from File…: pick a file, then [`insert_file`](Self::insert_file).
    pub(in crate::app) fn pick_insert_file(&mut self, ctx: &egui::Context) -> Result<(), String> {
        if self.editor.is_none() {
            return Err("no file is open".to_string());
        }
        let picked =
            rfd::FileDialog::new().add_filter("Audio", &["wav", "wave", "bwf", "aif", "aiff", "flac", "mp3", "ogg", "m4a", "caf"]).pick_file();
        match picked {
            Some(path) => self.insert_file(path, ctx),
            None => Ok(()),
        }
    }

    /// Stream `path` into the open document's own session store on a worker thread (never the
    /// whole file in memory), then insert it at the cursor or over the selection as one step.
    pub(in crate::app) fn insert_file(&mut self, path: PathBuf, ctx: &egui::Context) -> Result<(), String> {
        let why = if self.saving.is_some() {
            Some("wait for the save to finish")
        } else if self.opening.is_some() {
            Some("wait for the file to finish opening")
        } else if self.inserting.is_some() {
            Some("another file is being inserted")
        } else {
            None
        };
        if let Some(why) = why {
            return Err(why.to_string());
        }
        let Some(editor) = self.editor.as_ref() else { return Err("no file is open".to_string()) };
        let opts = OpenOptions { into_store: Some(editor.history.current().store().clone()), ..OpenOptions::default() };
        let (tx, rx) = channel();
        let (cancel, progress) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
        let (ctx, job_path, job_cancel, job_progress) = (ctx.clone(), path.clone(), cancel.clone(), progress.clone());
        std::thread::spawn(move || {
            let mut last = 0;
            let mut report = |p: f64| {
                let permille = (p.clamp(0.0, 1.0) * 1000.0) as u32;
                job_progress.store(permille, Ordering::Relaxed);
                if permille >= last + 10 {
                    last = permille;
                    ctx.request_repaint();
                }
            };
            let result = wavcraft_core::io::open(&job_path, &opts, &mut report, &job_cancel).map_err(|e| e.to_string());
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.inserting = Some(Inserting { path, result: rx, cancel, progress, doc_id: self.doc_id });
        self.error = None;
        self.notice = None;
        Ok(())
    }
}
