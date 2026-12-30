//! Background job launch, sample-rate/bit-depth conversion, and dialogs.

use crate::app::*;

impl WaveApp {
    /// Start a background edit: `producer` fills the output for `range` on a worker thread
    /// (see `wavcraft_core::jobs`). The undo step is pushed by `finish_job` on this thread.
    pub(in crate::app) fn start_job<F>(&mut self, label: &str, range: Range<u64>, ctx: &egui::Context, producer: F) -> Result<(), String>
    where
        F: FnMut(u64, &[&[f32]], &mut [&mut [f32]]) -> std::io::Result<()> + Send + 'static,
    {
        if self.running.is_some() {
            return Err("a background job is already running".to_string());
        }
        if self.saving.is_some() || self.rebuilding.is_some() {
            return Err("wait for the save to finish".to_string());
        }
        let Some(editor) = &self.editor else { return Err("no file is open".to_string()) };
        let base = editor.history.current().clone();
        let range = range.start.min(base.len_frames())..range.end.min(base.len_frames());
        let wake = {
            let ctx = ctx.clone();
            let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || ctx.request_repaint());
            wake
        };
        let channels = editor.channels.within(base.channel_count());
        let job = jobs::Job::spawn_replace(base, range, channels, label, editor.crossfades, Some(wake), producer);
        self.running = Some(Running { job, fix: None });
        self.sync_ab();
        self.halt_play();
        self.error = None;
        self.notice = None;
        Ok(())
    }

    /// Convert Sample Type (A161) as a background job (see `start_job`): the result becomes one
    /// History step when it finishes, and `finish_job` keeps the selection's place in time.
    pub(in crate::app) fn start_convert(&mut self, settings: &ConvertSettings, ctx: &egui::Context) -> Result<(), String> {
        if self.running.is_some() {
            return Err("a background job is already running".to_string());
        }
        if self.saving.is_some() || self.rebuilding.is_some() || self.opening.is_some() {
            return Err("wait for the current job to finish".to_string());
        }
        if let Some(why) = self.edit_lock() {
            return Err(why.to_string());
        }
        let Some(editor) = &self.editor else { return Err("no file is open".to_string()) };
        let base = editor.history.current().clone();
        editor.history.can_afford(convert::estimate_bytes(&base, settings)).map_err(|e| format!("Convert Sample Type: {e}"))?;
        let wake = {
            let ctx = ctx.clone();
            let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || ctx.request_repaint());
            wake
        };
        log::info!(target: "wavcraft", "convert sample type: {}", settings.to_text());
        let settings = settings.clone();
        let job = jobs::Job::spawn_with(base, "Convert Sample Type", Some(wake), move |doc, cancel, progress| {
            convert::convert(doc, &settings, cancel, progress)
        });
        self.running = Some(Running { job, fix: None });
        self.sync_ab();
        self.halt_play();
        self.error = None;
        self.notice = None;
        Ok(())
    }

    /// Interpret Sample Rate (A162): relabel the rate, one History step, no sample touched (the
    /// selection keeps its frames).
    pub(in crate::app) fn run_interpret(&mut self, rate: u32, ctx: &egui::Context) -> Result<(), String> {
        if self.running.is_some() || self.saving.is_some() {
            return Err("wait for the current job to finish".to_string());
        }
        if let Some(why) = self.edit_lock() {
            return Err(why.to_string());
        }
        let Some(editor) = self.editor.as_mut() else { return Err("no file is open".to_string()) };
        let edit = convert::interpret_rate(editor.history.current(), rate).map_err(|e| format!("Interpret Sample Rate: {e}"))?;
        if edit.is_noop() {
            return Ok(());
        }
        editor.history.push_edit(edit);
        self.notice = Some(format!("Interpreting the file as {rate} Hz"));
        self.error = None;
        self.fit_on_next_frame = true;
        self.rebuild(ctx);
        Ok(())
    }

    /// The two conversion dialogs (A161, A162), when up.
    pub(in crate::app) fn convert_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(d) = self.convert_dialog.as_mut() {
            match d.show(ctx, &mut self.convert_presets) {
                convert_ui::Outcome::Open => {}
                convert_ui::Outcome::Cancel => self.convert_dialog = None,
                convert_ui::Outcome::Apply(s) => {
                    d.remember(&mut self.settings);
                    self.convert_dialog = None;
                    if let Err(e) = self.save_settings() {
                        log::warn!(target: "wavcraft", "could not save the dither choice: {e}");
                    }
                    if let Err(e) = self.start_convert(&s, ctx) {
                        self.error = Some(e);
                    }
                }
            }
        }
        if let Some(text) = self.interpret.as_mut() {
            let current = self.editor.as_ref().map_or(0, |e| e.history.current().sample_rate());
            if let Some(answer) = convert_ui::interpret_dialog(ctx, text, current) {
                self.interpret = None;
                if let Some(text) = answer {
                    match text.trim().parse::<u32>() {
                        Ok(rate) => {
                            if let Err(e) = self.run_interpret(rate, ctx) {
                                self.error = Some(e);
                            }
                        }
                        Err(_) => self.error = Some("Interpret Sample Rate: type a whole number of Hz".to_string()),
                    }
                }
            }
        }
    }
}
