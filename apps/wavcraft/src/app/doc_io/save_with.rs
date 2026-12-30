//! Saving a document with explicit format and sample-type options.

use crate::app::*;

impl WaveApp {
    /// [`WaveApp::save`] with the sample type given (`explicit`: asked for by name, so a format
    /// that can't hold it refuses instead of using the nearest type).
    pub(in crate::app) fn save_with(
        &mut self,
        ctx: &egui::Context,
        save_as: bool,
        to: Option<PathBuf>,
        then_close: bool,
        ty: Option<SampleType>,
        explicit: bool,
    ) -> Result<(), String> {
        if self.saving.is_some() {
            return Err("a save is already running".to_string());
        }
        if self.running.is_some() && !(then_close && self.quit_saves_beside_job()) {
            return Err("wait for the background job to finish, or cancel it".to_string());
        }
        let Some(editor) = &self.editor else { return Err("no file is open".to_string()) };
        let state = editor.history.current().clone();
        let own_format = SaveFormat::from_path(&self.doc_path).filter(|f| SaveFormat::from_file_format(state.source().format) == Some(*f));
        // `SAVE <path>` with no type writes the source's: only a plain save keeps the file's own.
        let kept = self.kept_type.filter(|_| to.is_none());
        let path = match to {
            Some(p) => p,
            None if own_format.is_some() && !save_as => self.doc_path.clone(),
            None => {
                let stem = self.doc_path.file_stem().map_or_else(|| "Untitled".to_string(), |s| s.to_string_lossy().into_owned());
                let first = self.dialog_format.take().or(own_format).unwrap_or(SaveFormat::Wav);
                let formats = v1::save_formats_in(v1::RELEASE, first);
                let suggested = formats.first().copied().unwrap_or(SaveFormat::Wav);
                let mut dialog = rfd::FileDialog::new().set_file_name(format!("{stem}.{}", suggested.extension()));
                for f in formats.iter().copied() {
                    let exts: &[&str] = if f == SaveFormat::Aiff { &["aiff", "aif"] } else { &[f.extension()] };
                    dialog = dialog.add_filter(f.name(), exts);
                }
                for &(label, extensions) in menus::SAVE_CONTAINER_FILTERS {
                    dialog = dialog.add_filter(label, extensions);
                }
                if let Some(dir) = self.doc_path.parent().filter(|d| !d.as_os_str().is_empty()) {
                    dialog = dialog.set_directory(dir);
                }
                let picked = match self.scripted_pick.take() {
                    Some(answer) => answer,
                    None => dialog.save_file(),
                };
                match picked {
                    Some(p) => p,
                    None => return Ok(()),
                }
            }
        };
        // The extension picks the format; a name without one is a WAV.
        // Wave64, CAF and AU (f91) are a container of their own: `format` is WAV there and unused.
        let (path, format, container) = if let Some(f) = SaveFormat::from_path(&path) {
            (path, f, None)
        } else if let Some(c) = Container::from_path(&path).filter(|c| *c != Container::Wav) {
            (path, SaveFormat::Wav, Some(c))
        } else if path.extension().is_none() {
            (path.with_extension("wav"), SaveFormat::Wav, None)
        } else {
            return Err(format!("{} is not a format WavCraft saves: use .wav, .w64, .caf, .au, .aiff, .flac, .mp3 or .ogg", path.display()));
        };
        let in_place = path == self.doc_path;
        let wanted = ty.unwrap_or_else(|| KeptType::resolve(kept, state.source(), in_place));
        if !format.accepts(wanted) && (explicit || ty.is_some()) {
            return Err(format!("{} cannot hold {} samples: use 16 or 24 bit", format.name(), wanted.describe()));
        }
        let ty = format.fit(wanted);
        let (tx, rx) = channel();
        let progress = Arc::new(AtomicU32::new(0));
        let aiff = self.aiff_kind;
        let again = if in_place { KeptType::dither_for(kept, state.source()) } else { None };
        let dither = self.save_dither.or(again);
        let quality = self.vorbis_quality;
        let mp3 = Mp3Options { bitrate_kbps: self.mp3_bitrate, mono: self.mp3_mono };
        // Cancel (A263) is for a WAV save of the whole file.
        let cancel = (format == SaveFormat::Wav && container.is_none()).then(|| Arc::new(AtomicBool::new(false)));
        let job_cancel = cancel.clone();
        let (include_metadata, extra_chunks, block_delay) = (self.include_meta, metadata_chunks(), test_block_delay());
        let (job_state, job_path, job_progress, ctx) = (state.clone(), path.clone(), progress.clone(), ctx.clone());
        std::thread::spawn(move || {
            let mut report = |p: f64| {
                job_progress.store((p.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
                ctx.request_repaint();
            };
            let done = match container {
                Some(c) => save_container(&job_state, &job_path, c, ty, &mut report),
                None if format == SaveFormat::Vorbis => save_vorbis(&job_state, &job_path, quality, &mut report),
                None if format == SaveFormat::Wav => {
                    let opts = SaveOptions { include_metadata, extra_chunks, cancel: job_cancel.as_deref(), block_delay, dither };
                    save_wav_with(&job_state, &job_path, ty, &opts, &mut report)
                }
                None if format == SaveFormat::Mp3 => save_mp3(&job_state, &job_path, mp3, &mut report),
                None => {
                    let opts = SaveOptions { include_metadata, dither, ..SaveOptions::default() };
                    save_format_with(&job_state, &job_path, format, ty, aiff, &opts, &mut report)
                }
            };
            let _ = tx.send(done);
            ctx.request_repaint();
        });
        self.halt_play();
        self.saving = Some(Saving {
            path,
            state,
            ty,
            dither,
            format,
            aiff,
            container,
            result: rx,
            progress,
            cancel,
            then_close,
            doc_id: self.doc_id,
            copy: None,
            started: Instant::now(),
        });
        Ok(())
    }
}
