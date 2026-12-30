//! Starting multitrack mixdown bounces.

use crate::app::*;

impl WaveApp {
    /// Multitrack > Mixdown (f111): render the session, or the picked clips, offline through the
    /// mix engine on a worker thread; the result opens like a file does (as a new, unsaved waveform).
    pub(in crate::app) fn start_mixdown(&mut self, selected_only: bool, normalize_db: Option<f32>, ctx: &egui::Context) -> Result<(), String> {
        self.start_mixdown_range(selected_only, None, normalize_db, ctx)
    }

    /// [`start_mixdown`](Self::start_mixdown) of only `range` (timeline samples) when given.
    pub(in crate::app) fn start_mixdown_range(
        &mut self,
        selected_only: bool,
        range: Option<(i64, i64)>,
        normalize_db: Option<f32>,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        let (session, mut opts) = self.mtv.mixdown_input(selected_only, normalize_db).map_err(|e| e.to_string())?;
        opts.range = range;
        opts.store = self.store_options();
        if let Some(old) = self.opening.take() {
            old.cancel.store(true, Ordering::Relaxed);
        }
        let (tx, rx) = channel();
        let (cancel, progress) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
        let (ctx, job_cancel, job_progress) = (ctx.clone(), cancel.clone(), progress.clone());
        let root = self.sessions.path.clone();
        std::thread::spawn(move || {
            let mut report = |p: f64| job_progress.store((p.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
            let result = wavcraft_core::mixdown::mixdown(&session, &opts, Some(root.as_path()), &mut report, &job_cancel)
                .map_err(|e| e.to_string())
                .and_then(|state| Document::from_state(PathBuf::new(), state).map_err(|e| e.to_string()));
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.opening = Some(Opening { path: PathBuf::from("Mixdown"), result: rx, cancel, progress, fresh: true, started: Instant::now() });
        self.error = None;
        self.notice = None;
        Ok(())
    }
}
