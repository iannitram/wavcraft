//! Queued file opening, cancellation, and starting append jobs.

use crate::app::*;

impl WaveApp {
    /// Cancel the file that is opening (A1.1, the status bar's Cancel): stop its worker, which
    /// removes its session folder and whose answer is never read, drop the files queued behind it,
    /// and say so. No document is added.
    pub(in crate::app) fn cancel_opening(&mut self) {
        if let Some(old) = self.opening.take() {
            old.cancel.store(true, Ordering::Relaxed);
        }
        self.open_queue.clear();
        self.notice = Some("Open cancelled".to_string());
    }

    /// File › Open Append: add `paths` to the end of the current document (`to_new` false) as one
    /// undo step, or make a new document of them back to back, on a worker thread.
    pub(in crate::app) fn start_append(&mut self, to_new: bool, paths: Vec<PathBuf>, ctx: &egui::Context) -> Result<(), String> {
        if paths.is_empty() {
            return Err("Open Append: no file was chosen".to_string());
        }
        if self.appending.is_some() || self.making.is_some() || self.opening.is_some() || !self.open_queue.is_empty() {
            return Err("wait for the file being opened or added to finish".to_string());
        }
        if self.saving.is_some() {
            return Err("wait for the save to finish".to_string());
        }
        if let Some(why) = self.open_blocked() {
            return Err(why);
        }
        let to = if to_new {
            AppendTo::New
        } else {
            let Some(editor) = self.editor.as_ref() else { return Err("Open Append › To Current: no file is open".to_string()) };
            AppendTo::Current { doc_id: self.doc_id, base: editor.history.current().clone() }
        };
        let (tx, rx) = channel();
        let (progress, cancel) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        let opts = OpenOptions { sessions_root: Some(self.sessions.path.clone()), store: self.store_options(), ..OpenOptions::default() };
        let (job_progress, job_cancel, ctx, n) = (progress.clone(), cancel.clone(), ctx.clone(), paths.len());
        let base = match &to {
            AppendTo::Current { base, .. } => Some(base.clone()),
            AppendTo::New => None,
        };
        std::thread::spawn(move || {
            let mut report = |p: f64| job_progress.store((p.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
            let out = match base {
                Some(base) => Appended::Current(append::append_files(&base, &paths, opts.free_space, &mut report, &job_cancel)),
                None => Appended::New(append::new_from_files(&opts, &paths, &mut report, &job_cancel)),
            };
            let _ = tx.send(out);
            ctx.request_repaint();
        });
        self.appending = Some(Appending { to, paths: n, result: rx, progress, cancel });
        self.error = None;
        self.notice = None;
        Ok(())
    }
}
