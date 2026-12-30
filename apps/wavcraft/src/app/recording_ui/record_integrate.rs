//! Take integration into open documents and recording finish/quick-record triggers.

use crate::app::*;

impl WaveApp {
    /// Open the finished take by the normal streamed open and build the one edit that puts it in
    /// the document; `finish_integration` applies it.
    pub(in crate::app) fn integrate_take(
        &mut self,
        take: &wavcraft_core::record::Take,
        into: crate::recording::IntoDoc,
        offset_frames: u64,
        ctx: &egui::Context,
    ) {
        let Some(editor) = self.editor.as_ref() else { return };
        let (tx, rx) = channel();
        let (ctx, path, base, plan, xf) = (ctx.clone(), take.path.clone(), into.base.clone(), into.plan.clone(), editor.crossfades);
        let opts = OpenOptions { sessions_root: Some(self.sessions.path.clone()), store: self.store_options(), ..OpenOptions::default() };
        std::thread::spawn(move || {
            let cancel = AtomicBool::new(false);
            let result = wavcraft_core::io::open(&path, &opts, &mut |_| {}, &cancel)
                .map_err(|e| e.to_string())
                .and_then(|take| rec_edit::apply_take_with_offset(&base, &take, &plan, xf, offset_frames).map_err(|e| e.to_string()));
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.integrating = Some(Integrating { result: rx, base: into.base, doc_id: into.doc_id, path: take.path.clone(), plan: into.plan });
    }

    /// Apply a completed record-into-document integration job onto history.
    pub(in crate::app) fn finish_integration(&mut self, ctx: &egui::Context) {
        if self.quit_holds_edits() {
            return;
        }
        let Some(job) = &self.integrating else { return };
        let result = match job.result.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the worker stopped unexpectedly".to_string()),
        };
        let Some(Integrating { base, doc_id, path, plan, .. }) = self.integrating.take() else { return };
        let kept = format!("The take is kept in {}", path.display());
        let edit = match result {
            Ok(edit) => edit,
            Err(e) => {
                let why = format!("Recording could not be brought into the file: {e}. {kept}");
                log::warn!(target: "wavcraft", "{why}");
                self.error = Some(why);
                return;
            }
        };
        let Some(editor) = self.editor.as_mut() else { return };
        if doc_id != self.doc_id || !Arc::ptr_eq(editor.history.current(), &base) {
            let why = format!("The file changed while recording, so the take was not put in. {kept}");
            log::warn!(target: "wavcraft", "{why}");
            self.error = Some(why);
            return;
        }
        if edit.is_noop() {
            self.notice = Some(format!("Nothing was recorded. {kept}"));
            return;
        }
        let (old_len, new_len) = (base.len_frames(), edit.state.len_frames());
        let selected = match &edit.change {
            wavcraft_core::doc::edit::Change::SameLength { range, .. } => range.clone(),
            wavcraft_core::doc::edit::Change::LengthFrom { frame } => {
                let replaced = if plan.mode == RecMode::Replace { plan.selection.end - plan.selection.start } else { 0 };
                *frame..(*frame + (new_len + replaced).saturating_sub(old_len)).min(new_len)
            }
            wavcraft_core::doc::edit::Change::None => plan.cursor..plan.cursor,
        };
        let label = edit.label.clone();
        editor.history.push_edit(edit);
        log::info!(target: "wavcraft", "{label}: frames {}..{} of {new_len}, one history step", selected.start, selected.end);
        self.selection = Selection { anchor: selected.start as usize, head: selected.end as usize };
        self.error = None;
        self.notice = Some(format!("{label}: {kept}"));
        self.rebuild(ctx);
    }

    /// Stop the take and, when `open` is set, open it in the editor by the normal path.
    pub(in crate::app) fn finish_recording(&mut self, open: bool, ctx: &egui::Context) -> Option<wavcraft_core::record::Take> {
        let take = self.rec.stop()?;
        let into = self.rec.take_into();
        self.quit.keeps_take = false;
        let _ = self.player.set_monitor(None);
        self.player.set_muted(false);
        if into.is_some() {
            self.player.stop();
        }
        if let Some(e) = &take.error {
            self.error = Some(format!("Recording stopped early: {e} The take so far is kept in {}", take.path.display()));
        }
        if take.dropped_frames > 0 {
            let ms = take.dropped_frames * 1000 / u64::from(take.fmt.rate.max(1));
            let why = format!(
                "Recording lost {} frames (about {ms} ms) because the disk could not keep up. The take is kept in {} but has gaps.",
                take.dropped_frames,
                take.path.display()
            );
            log::warn!(target: "wavcraft", "{why}");
            self.error.get_or_insert(why);
        }
        if let Some(into) = into {
            if open && take.frames > 0 {
                let (_, frames) = self.record_offset(take.fmt.rate);
                self.integrate_take(&take, into, frames, ctx);
            } else {
                log::info!(target: "wavcraft", "the take {} was not put in the file ({} frames); it is kept", take.path.display(), take.frames);
                self.notice = Some(match take.frames {
                    0 => "Nothing was recorded".to_string(),
                    _ => tr_args("record.take_kept", &[&take.path.display().to_string()]),
                });
            }
        } else if open && take.frames > 0 {
            self.open_when_free(take.path.clone(), ctx);
            if take.error.is_none() {
                self.notice = Some(tr_args("record.recorded", &[&take.path.display().to_string()]));
            }
        } else if take.frames > 0 {
            // The window is closing: if the close is called off the take opens then.
            self.quit.takes.push((take.path.clone(), take.error.is_none()));
        }
        Some(take)
    }

    /// Shift+Space and the Record buttons: stop the take, cancel a timed one, or record at once.
    pub(in crate::app) fn record_now(&mut self, ctx: &egui::Context) {
        if self.rec.is_active() {
            self.finish_recording(true, ctx);
        } else if !self.rec.disarm() {
            let r = self.quick_record().map(|_| ());
            self.report(r);
        }
    }

    /// Record now with the last format used (the default the first time): no dialog (C031).
    pub(in crate::app) fn quick_record(&mut self) -> Result<PathBuf, String> {
        let fmt = self.rec.start_format(self.rec.device_channels());
        self.start_recording(fmt)
    }
}
