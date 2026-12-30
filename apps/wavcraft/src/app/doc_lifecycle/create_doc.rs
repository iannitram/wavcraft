//! Store options, new document creation, and copy/paste to new document.

use crate::app::*;

impl WaveApp {
    /// Build the audio store options from app settings and block cache.
    pub(in crate::app) fn store_options(&self) -> wavcraft_core::store::StoreOptions {
        wavcraft_core::store::StoreOptions { cache_bytes: self.settings.cache_bytes(), cache: Some(self.block_cache.clone()), ..Default::default() }
    }

    /// The session folder and store setup for a new document.
    pub(in crate::app) fn new_doc_options(&self) -> NewDocOptions {
        NewDocOptions { sessions_root: Some(self.sessions.path.clone()), store: self.store_options(), ..NewDocOptions::default() }
    }

    /// Add `state` as a new untitled document and make it current. It has no file, so it counts
    /// as unsaved until Save As, and Close or Quit ask about it.
    pub(in crate::app) fn add_document(&mut self, state: DocState, ctx: &egui::Context) {
        let clips = self.editor.as_mut().map(|e| std::mem::take(&mut e.clipboards));
        let old = self.editor.is_some().then(|| self.take_slot());
        self.stop_effect_preview();
        self.docs.add(old);
        self.player.stop();
        self.player.set_audio(None);
        let frames = state.len_frames();
        let mut editor = Editor::new(History::new(state, History::default_cap(&self.sessions.path)));
        if let Some(clips) = clips {
            editor.clipboards = clips;
        }
        self.editor = Some(editor);
        (self.doc, self.saved, self.doc_path, self.rebuilding) = (None, None, PathBuf::new(), None);
        self.doc_serial += 1;
        self.doc_id = self.doc_serial;
        self.generation += 1;
        self.selection = Selection::default();
        self.spectrum = None;
        self.fit_on_next_frame = true;
        // The per-file panels and pictures of the document left are not carried to this one.
        self.drop_video();
        self.stats.forget();
        self.meters.new_file();
        self.matcher.new_file();
        self.apply_crossfades();
        if frames > 0 {
            self.rebuild(ctx);
        }
        self.edit_picture = Default::default();
    }

    /// File › New › Audio File: an empty untitled document.
    pub(in crate::app) fn new_audio_file(&mut self, rate: u32, channels: usize, bits: u8, ctx: &egui::Context) -> Result<(), String> {
        if let Some(why) = self.switch_blocked() {
            return Err(why);
        }
        let fmt = sample_format_for_bits(bits).ok_or_else(|| "the bit depth must be 16, 24 or 32 (float)".to_string())?;
        let state = newdoc::empty(&self.new_doc_options(), rate, channels, fmt).map_err(|e| e.to_string())?;
        self.add_document(state, ctx);
        self.error = None;
        self.notice =
            Some(format!("New empty file: {rate} Hz, {channels} ch, {} bit", if bits == 32 { "32-bit float".to_string() } else { bits.to_string() }));
        Ok(())
    }

    /// Stream `clip` into a new document on a worker thread.
    pub(in crate::app) fn start_making(&mut self, what: &'static str, clip: Clip, ctx: &egui::Context) -> Result<(), String> {
        if self.making.is_some() {
            return Err("a new document is already being made".to_string());
        }
        if let Some(why) = self.switch_blocked() {
            return Err(why);
        }
        let (tx, rx) = channel();
        let progress = Arc::new(AtomicU32::new(0));
        let (opts, job_progress, ctx) = (self.new_doc_options(), progress.clone(), ctx.clone());
        std::thread::spawn(move || {
            let mut report = |p: f64| job_progress.store((p.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
            let _ = tx.send(newdoc::from_clip(&opts, &clip, &mut report, &AtomicBool::new(false)).map_err(|e| e.to_string()));
            ctx.request_repaint();
        });
        self.making = Some(Making { what, result: rx, progress });
        self.error = None;
        Ok(())
    }

    /// Complete the background task that creates a new audio document.
    pub(in crate::app) fn finish_making(&mut self, ctx: &egui::Context) {
        // Work started meanwhile: the new document waits for it.
        if self.switch_blocked().is_some() || self.quit_holds_switch() {
            return;
        }
        let Some(m) = &self.making else { return };
        let result = match m.result.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the worker stopped unexpectedly".to_string()),
        };
        let what = m.what;
        self.making = None;
        match result {
            Ok(state) => self.add_document(state, ctx),
            Err(e) => self.error = Some(format!("{what}: {e}")),
        }
    }

    /// Edit › Copy to New: the selection (the whole file with none) becomes a new document.
    pub(in crate::app) fn copy_to_new(&mut self, ctx: &egui::Context) -> Result<(), String> {
        let sel = self.selection_range();
        let Some(editor) = self.editor.as_ref() else { return Err("no file is open".to_string()) };
        let doc = editor.history.current();
        let len = doc.len_frames();
        let range = if sel.start < sel.end { sel.start.min(len)..sel.end.min(len) } else { 0..len };
        if range.is_empty() {
            return Err("Copy to New: there is no audio to copy".to_string());
        }
        let clip = doc_edit::copy(doc, range, editor.channels.within(doc.channel_count())).map_err(|e| e.to_string())?;
        self.start_making("Copy to New", clip, ctx)
    }

    /// Edit › Paste to New: the clipboard becomes a new document.
    pub(in crate::app) fn paste_to_new(&mut self, ctx: &egui::Context) -> Result<(), String> {
        let Some(clip) = self.editor.as_ref().and_then(|e| e.clipboard().cloned()) else {
            return Err("Paste to New: the clipboard is empty".to_string());
        };
        self.start_making("Paste to New", clip, ctx)
    }
}
