//! Opening multitrack sessions, populating files, and opening audio files.

use crate::app::*;

impl WaveApp {
    /// Open a multitrack session file (`.sesx` or `.wcsession`), switch to Multitrack view,
    /// populate the Files panel with the session's resolved media, and update Recent Files.
    pub(in crate::app) fn open_multitrack_session(&mut self, path: &Path) {
        if !self.mtv.defer_open(path) {
            self.load_multitrack_session(path);
        }
    }

    /// [`open_multitrack_session`](Self::open_multitrack_session) without asking about unsaved changes.
    pub(in crate::app) fn load_multitrack_session(&mut self, path: &Path) {
        match self.mtv.open_session(path) {
            Ok(offline) => {
                self.mtv.show = true;
                self.cdv.show = false;
                self.workbench_center_tab = WorkbenchCenterTab::Editor;
                self.note_recent(path);
                self.populate_files_from_session();
                self.error = None;
                self.notice = if offline > 0 { self.mtv.message.clone() } else { Some(format!("Opened session {}", path_name(path))) };
            }
            Err(e) => {
                self.error = Some(format!("Could not open {}: {e}", path.display()));
            }
        }
    }

    /// Add the current multitrack session's backing audio files into the Files panel (deduplicated).
    pub(in crate::app) fn populate_files_from_session(&mut self) {
        let Some(mt) = &self.mtv.mt else { return };
        let paths: Vec<PathBuf> = mt
            .session
            .sources
            .iter()
            .filter_map(|s| {
                let p = PathBuf::from(&s.path);
                p.is_file().then_some(p)
            })
            .collect();
        for p in paths {
            let abs = std::path::absolute(&p).unwrap_or(p);
            let open_here = std::iter::once(&self.doc_path).chain(self.docs.parked().iter().map(|s| &s.doc_path));
            if open_here.chain(self.imports.iter().map(|i| &i.path)).any(|x| same_file(x, &abs)) {
                continue;
            }
            if let Ok(info) = probe::probe(&abs) {
                self.imports.push(Import { path: abs, info });
            }
        }
    }

    /// Stream `path` into a session store on a worker thread; the window stays responsive for
    /// long files. A file still opening is cancelled first. Session files (`.sesx`, `.wcsession`)
    /// open directly in the Multitrack editor.
    pub(in crate::app) fn open(&mut self, path: PathBuf, ctx: &egui::Context) {
        if self.rec.is_active() {
            self.error = Some("Stop recording before opening a file".to_string());
            return;
        }
        if self.integrating.is_some() {
            self.error = Some("Wait for the recording to be brought into the file".to_string());
            return;
        }
        if wavcraft_core::sesx::is_session_path(&path) && v1::offered(Feature::Multitrack) {
            self.open_multitrack_session(&path);
            return;
        }
        self.open_as(path, None, ctx);
    }

    /// [`open`](Self::open), or with `raw` the headerless import (File › Import › Raw Data).
    pub(in crate::app) fn open_as(&mut self, path: PathBuf, raw: Option<RawSpec>, ctx: &egui::Context) {
        if let Some(why) = self.open_blocked() {
            self.error = Some(why);
            return;
        }
        if let Some(old) = self.opening.take() {
            old.cancel.store(true, Ordering::Relaxed);
        }
        let (tx, rx) = channel();
        let (cancel, progress) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
        let (ctx, job_path, job_cancel, job_progress) = (ctx.clone(), path.clone(), cancel.clone(), progress.clone());
        let store = self.store_options();
        let opts =
            OpenOptions { sessions_root: Some(self.sessions.path.clone()), store, peak_cache: Some(self.peak_dir.clone()), ..OpenOptions::default() };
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
            let result = match &raw {
                Some(spec) => Document::open_raw_in(&job_path, spec, &opts, &mut report, &job_cancel),
                None => Document::open_in(&job_path, &opts, &mut report, &job_cancel),
            }
            .map_err(|e| e.to_string());
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.opening = Some(Opening { path, result: rx, cancel, progress, fresh: false, started: Instant::now() });
        self.error = None;
        self.notice = None;
    }
}
