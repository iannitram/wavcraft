//! Channel extraction, range export batch workers, and Episode Check finding navigation.

use crate::app::*;

impl WaveApp {
    /// Edit › Extract Channels to Mono Files: one mono WAV per channel, in the file's own folder.
    pub(in crate::app) fn start_extract(&mut self, ctx: &egui::Context) -> Result<(), String> {
        let Some(folder) = self.doc_path.parent().filter(|d| !d.as_os_str().is_empty()).map(PathBuf::from) else {
            return Err("Save the file first: the channels are written beside it".to_string());
        };
        let Some(editor) = &self.editor else { return Err("no file is open".to_string()) };
        let state = editor.history.current().clone();
        if state.channel_count() < 2 {
            return Err("the file has one channel already; there is nothing to extract".to_string());
        }
        let (base, ty) = (self.base_name(), SampleType::for_source(state.source()));
        self.start_batch(ctx, "Extracting channels", move |progress| {
            export::extract_channels(&state, &folder, &base, &ExportOptions::new(ty, DEFAULT_CHANNEL_PATTERN), progress)
        })
    }

    /// Export Audio of Range Markers: each range marker (only those the selection touches when
    /// `only_selected`) as its own WAV in `folder`, named by `pattern`.
    pub(in crate::app) fn start_export_ranges(
        &mut self,
        ctx: &egui::Context,
        folder: PathBuf,
        pattern: String,
        only_selected: bool,
    ) -> Result<(), String> {
        let sel = self.selection_range();
        let Some(editor) = &self.editor else { return Err("no file is open".to_string()) };
        let state = editor.history.current().clone();
        let ids = (only_selected && sel.start < sel.end).then(|| state.markers().touched_kind(&sel, false));
        let (base, ty) = (self.base_name(), SampleType::for_source(state.source()));
        self.start_batch(ctx, "Exporting ranges", move |progress| {
            export::export_ranges(&state, &folder, ids.as_deref(), &base, &ExportOptions::new(ty, &pattern), progress)
        })
    }

    /// Spawn a background batch export job and track its progress.
    pub(in crate::app) fn start_batch(
        &mut self,
        ctx: &egui::Context,
        what: &'static str,
        job: impl FnOnce(&mut dyn FnMut(f64)) -> Result<Vec<PathBuf>, export::ExportError> + Send + 'static,
    ) -> Result<(), String> {
        if self.batch_write.is_some() {
            return Err("a batch write is already running".to_string());
        }
        let (tx, rx) = channel();
        let progress = Arc::new(AtomicU32::new(0));
        let (job_progress, ctx) = (progress.clone(), ctx.clone());
        std::thread::spawn(move || {
            let mut report = |p: f64| {
                job_progress.store((p.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
                ctx.request_repaint();
            };
            let _ = tx.send(job(&mut report).map_err(|e| e.to_string()));
            ctx.request_repaint();
        });
        self.batch_write = Some(BatchWrite { what, result: rx, progress });
        Ok(())
    }

    /// Poll and finalize a completed background batch export job.
    pub(in crate::app) fn finish_batch(&mut self) {
        let Some(batch) = &self.batch_write else { return };
        let result = match batch.result.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the batch write stopped unexpectedly".to_string()),
        };
        let what = batch.what;
        self.batch_write = None;
        match result {
            Ok(files) => {
                log::info!(target: "wavcraft", "{what}: wrote {} file(s)", files.len());
                let dir = files.first().and_then(|f| f.parent()).map_or_else(String::new, |d| d.display().to_string());
                self.error = None;
                self.notice = Some(format!("{what}: wrote {} file(s) to {dir}", files.len()));
            }
            Err(e) => {
                log::warn!(target: "wavcraft", "{what} failed: {e}");
                self.error = Some(format!("{what} failed: {e}"));
            }
        }
    }

    /// `check.next` (`forward`) or `check.prev`: select the next or previous finding and play it.
    pub(in crate::app) fn goto_finding(&mut self, forward: bool) -> Result<bool, String> {
        let Some(doc) = self.doc.as_ref() else {
            return Err("no findings to go to".to_string());
        };
        let Some(report) = self.check_run.report_for(self.doc_id) else {
            return Err("no findings to go to".to_string());
        };
        let n = report.findings.len();
        if n == 0 {
            return Err("no findings to go to".to_string());
        }
        let from = self.selection.start() as u64;
        let to = self.selection.end() as u64;
        let current = self.check_row.filter(|&r| report.findings.get(r).is_some_and(|f| f.start == from && f.end == to));
        let row = match (current, forward) {
            (Some(r), true) => (r + 1) % n,
            (Some(r), false) => (r + n - 1) % n,
            (None, true) => match wavcraft_core::check::list::next_after(report, from) {
                Some(r) => r,
                None => return Err("no findings to go to".to_string()),
            },
            (None, false) => match wavcraft_core::check::list::prev_before(report, from) {
                Some(r) => r,
                None => return Err("no findings to go to".to_string()),
            },
        };
        let frames = doc.frames() as u64;
        let (start, end) = match report.findings.get(row) {
            Some(f) => (f.start, f.end),
            None => return Err("no findings to go to".to_string()),
        };
        self.selection = Selection { anchor: start.min(frames) as usize, head: end.min(frames) as usize };
        self.check_row = Some(row);
        if self.player.is_playing() {
            self.stop_play();
        }
        self.start_play();
        Ok(false)
    }
}
