//! Recording start paths, timed recording, edit locking, and record-into-document setup.

use crate::app::*;

impl WaveApp {
    /// Start a take. Nothing plays while it runs (C024).
    pub(in crate::app) fn start_recording(&mut self, fmt: wavcraft_core::record::RecFormat) -> Result<PathBuf, String> {
        self.start_recording_max(fmt, None)
    }

    /// Start a take that stops by itself after `max_secs` of recorded audio, if given (C028).
    pub(in crate::app) fn start_recording_max(&mut self, fmt: wavcraft_core::record::RecFormat, max_secs: Option<u64>) -> Result<PathBuf, String> {
        if self.op_running() || self.inserting.is_some() || self.running.is_some() {
            return Err("wait for the open, save or background job to finish".to_string());
        }
        self.begin_recording(fmt, max_secs)
    }

    /// An open or save is running (or the `HOLD_BUSY` test hook says so).
    pub(in crate::app) fn op_running(&self) -> bool {
        self.opening.is_some() || self.saving.is_some() || self.test_busy_until.is_some_and(|t| std::time::Instant::now() < t)
    }

    /// A timed start whose time has come (0a64b5c). A take has its own writer and shares nothing
    /// with an open or save, so it starts right away even while one runs; it is never dropped.
    /// The delay and the overlap are logged, shown in the status bar and kept in `STATE`.
    pub(in crate::app) fn start_timed(&mut self, fmt: wavcraft_core::record::RecFormat, max_secs: Option<u64>) {
        let busy = self.op_running();
        match self.begin_recording(fmt, max_secs) {
            Ok(path) => {
                let late = self.rec.last_timed.map_or(0, |t| t.0);
                self.rec.last_timed = Some((late, busy));
                let msg = format!(
                    "Timed recording started {late} ms after its time{} -> {}",
                    if busy { ", while an open or save was running" } else { "" },
                    path.display()
                );
                log::info!(target: "wavcraft", "{msg}");
                if busy || late >= 1000 {
                    self.notice = Some(msg);
                }
            }
            Err(why) => log::error!(target: "wavcraft", "Timed recording could NOT start: {why}"),
        }
    }

    /// Mute playback, apply recording settings, and start a capture take.
    pub(in crate::app) fn begin_recording(&mut self, fmt: wavcraft_core::record::RecFormat, max_secs: Option<u64>) -> Result<PathBuf, String> {
        self.silence_for_take();
        self.player.set_muted(true);
        self.rec.monitor_default = self.settings.monitor_input;
        self.rec.input_device = self.settings.input_device.clone();
        self.rec.recordings_folder = self.settings.recordings_folder.clone();
        match self.rec.start(fmt, max_secs) {
            Ok(path) => {
                self.error = None;
                self.meters.levels.reset_clip();
                self.notice = None;
                self.attach_monitor();
                Ok(path)
            }
            Err(e) => {
                self.player.set_muted(false);
                let why = format!("Recording: {e}");
                log::warn!(target: "wavcraft", "{why}");
                self.error = Some(why.clone());
                Err(why)
            }
        }
    }

    /// Why the document may not be edited now: a recording is going into it, or has just been
    /// recorded and is being brought in.
    pub(in crate::app) fn edit_lock(&self) -> Option<&'static str> {
        (self.rec.going_into_doc().is_some() || self.integrating.is_some()).then_some("wait for the recording to finish going into the file")
    }

    /// Record into the open document (C026 insert at the cursor or replace the selection, C027
    /// punch-in, C030 target channel). The take is written to its own file first, exactly like a
    /// take for a new file; only when it has stopped is it brought into the document, as one edit.
    /// Nothing in the document changes before then, and the edit is refused if it did meanwhile.
    pub(in crate::app) fn start_recording_into(
        &mut self,
        want: wavcraft_core::record::RecFormat,
        mode: RecMode,
        target: RecTarget,
        preroll_ms: u64,
    ) -> Result<PathBuf, String> {
        let fail = |app: &mut WaveApp, e: String| {
            let why = format!("Recording: {e}");
            log::warn!(target: "wavcraft", "{why}");
            app.error = Some(why.clone());
            Err(why)
        };
        if self.opening.is_some()
            || self.saving.is_some()
            || self.rebuilding.is_some()
            || self.inserting.is_some()
            || self.running.is_some()
            || self.integrating.is_some()
        {
            return fail(self, "wait for the open, save or earlier recording to finish".to_string());
        }
        let Some(editor) = self.editor.as_ref() else { return fail(self, "open a file to record into first".to_string()) };
        let base = editor.history.current().clone();
        let sel = self.selection_range();
        let plan = RecPlan { mode, target, cursor: sel.start, selection: sel.clone() };
        if let Err(e) = plan.check(&base) {
            return fail(self, e);
        }
        let fmt = wavcraft_core::record::RecFormat { rate: base.sample_rate(), channels: plan.take_channels(&base), bits: want.bits, inputs: 0 };
        let punch = mode == RecMode::Punch;
        // A punch-in's take runs the preference's offset longer, so the range is still filled to its end.
        let pref_frames = rec_edit::offset_frames(self.offset_ms(), base.sample_rate());
        let limit = plan.limit_frames_with_offset(pref_frames).map(Max::Frames);
        let from = sel.start.saturating_sub(preroll_ms * u64::from(base.sample_rate()) / 1000);
        self.silence_for_take();
        self.player.set_muted(!punch);
        self.rec.monitor_default = self.settings.monitor_input;
        self.rec.input_device = self.settings.input_device.clone();
        self.rec.recordings_folder = self.settings.recordings_folder.clone();
        match self.rec.start_with(fmt, limit, punch) {
            Ok(path) => {
                self.rec.set_into(plan, base, self.doc_id, punch.then_some(from), fmt.rate);
                self.sync_ab();
                if punch {
                    // The preroll and the selection play from the original audio while the take waits.
                    self.player.play(from as usize, sel.end as usize);
                }
                self.error = None;
                self.notice = None;
                self.attach_monitor();
                Ok(path)
            }
            Err(e) => {
                self.player.set_muted(false);
                fail(self, e)
            }
        }
    }
}
