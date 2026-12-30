//! Clip-edit controls, source editing, returning to session, and rebuild scheduling.

use crate::app::*;

impl WaveApp {
    /// `CLIP edit <track> <i>` from the control channel.
    pub(in crate::app) fn control_edit_clip(&mut self, rest: &str, ctx: &egui::Context) -> String {
        let w = match crate::multitrack_ui::tokens(rest) {
            Ok(w) if w.len() == 3 => w,
            _ => return "ERR usage: CLIP edit <track> <clip number, from 1>".to_string(),
        };
        let r = self.mtv.find_track(&w[1]).map_err(|e| e.0).and_then(|t| {
            let i = w[2].parse::<usize>().map_err(|_| "<clip number> is a number from 1".to_string())?;
            self.edit_clip_source(t, i, ctx)
        });
        match r {
            Ok(()) => "OK".to_string(),
            Err(e) => format!("ERR {e}"),
        }
    }

    /// Multitrack › a clip › Edit Source File: write the clip's source to a float WAV in a
    /// private temp folder, open it in the Waveform editor (which has one document at a time, so
    /// it replaces the current view) and remember the way back. The open document must have no
    /// unsaved changes; it is opened again on return (its undo history is not kept).
    pub(in crate::app) fn edit_clip_source(&mut self, track: TrackId, i: usize, ctx: &egui::Context) -> Result<(), String> {
        if self.clip_edit.is_some() {
            return Err("a clip source is already open: Return to session first".into());
        }
        if self.opening.is_some() || self.rebuilding.is_some() || self.saving.is_some() || self.open_blocked().is_some() {
            return Err("busy: wait for the open, edit or save to finish".into());
        }
        if self.doc.is_some() && (self.unsaved() || self.doc_path.as_os_str().is_empty()) {
            return Err("save the open document first: opening the clip source replaces it".into());
        }
        let (source, name, wav) = self.mtv.clip_source_wav(track, i).map_err(|e| e.0)?;
        let dir = wavcraft_core::save::create_private_dir(&std::env::temp_dir(), "wavcraft-clip-source")
            .map_err(|e| format!("cannot make a folder for the source: {e}"))?;
        let stem: String = name.chars().take(100).map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect();
        let path = dir.join(format!("{}.wav", stem.trim()));
        if let Err(e) = wavcraft_core::save::write_file_atomic(&path, &wav, true) {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(format!("cannot write the source: {e}"));
        }
        let back_to = self.doc.is_some().then(|| self.doc_path.clone());
        self.clip_edit = Some(ClipEdit { source, name, path: path.clone(), dir, back_to, session_gen: self.mtv.session_gen() });
        self.mtv.show = false;
        self.open(path, ctx);
        Ok(())
    }

    /// Return to session: the edited audio becomes the source (clips that use it keep their
    /// start and are trimmed to the new length, see `Multitrack::replace_source_audio`), the
    /// Multitrack view is shown and the document that was open before comes back.
    pub(in crate::app) fn return_to_session(&mut self, ctx: &egui::Context) -> Result<String, String> {
        let Some(edit) = self.clip_edit.take() else { return Err("no clip source is open: CLIP edit <track> <i> first".into()) };
        let busy = self.opening.is_some() || self.rebuilding.is_some() || self.saving.is_some() || self.open_blocked().is_some();
        let ready = !busy && self.doc.is_some() && self.doc_path == edit.path;
        if !ready {
            let why = if busy {
                "busy: wait for the open or edit to finish"
            } else {
                "the clip source is not open (the open failed or another file was opened)"
            };
            if busy {
                self.clip_edit = Some(edit);
            } else {
                let _ = std::fs::remove_dir_all(&edit.dir);
                self.mtv.show = true;
            }
            return Err(why.into());
        }
        if edit.session_gen != self.mtv.session_gen() {
            return Err(
                "the session changed since the clip source was opened: nothing was replaced; the edited audio is still open, Save As keeps it".into(),
            );
        }
        let Some(doc) = &self.doc else { return Err("no document".into()) };
        let audio = wavcraft_core::multitrack::ModelBuffer {
            sample_rate: doc.sample_rate(),
            channels: doc.audio_buffer().map_err(|e| e.to_string())?.channels,
        };
        let change = match self.mtv.replace_source(edit.source, audio) {
            Ok(c) => c,
            Err(e) => {
                self.clip_edit = Some(edit);
                return Err(e.0);
            }
        };
        let _ = std::fs::remove_dir_all(&edit.dir);
        self.mtv.show = true;
        self.halt_play();
        // A session playing now holds the old audio (its snapshot), so it stops, as after any change to the session.
        self.mtv.transport.stop();
        match edit.back_to {
            Some(p) => self.open(p, ctx),
            None => {
                self.set_audio(None);
                self.doc = None;
                self.editor = None;
                self.saved = None;
                self.doc_path = PathBuf::new();
                self.kept_type = None;
                self.generation += 1;
                self.spectrum = None;
                self.edit_picture = Default::default();
            }
        }
        Ok(format!("OK frames={} was={} trimmed={} removed={}", change.new_frames, change.old_frames, change.trimmed, change.removed))
    }

    /// Show the current step: build its peaks (reading the store a chunk at a time) on a worker
    /// thread. No samples are copied; the views and the player read the step from the store.
    pub(in crate::app) fn rebuild(&mut self, ctx: &egui::Context) {
        self.sync_ab();
        self.edit_picture.begin();
        self.matcher.audio_changed();
        let Some(editor) = &self.editor else { return };
        let (tx, rx) = channel();
        let (state, path, ctx) = (editor.history.current().as_ref().clone(), self.doc_path.clone(), ctx.clone());
        let previous = self.doc.clone();
        std::thread::spawn(move || {
            let result = match previous {
                Some(doc) => doc.after_step(state),
                None => Document::from_state(path, state),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        // Playback goes on with the old audio until the edited one is ready, and then moves on
        // with it from the same place in the music (f48: edit while playing; see `finish_rebuild`).
        self.playlist_ui.cancel();
        self.rebuilding = Some(rx);
    }
}
