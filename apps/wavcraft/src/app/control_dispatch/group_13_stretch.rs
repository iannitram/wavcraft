//! Control-channel dispatch handlers for `STRETCH`, `PITCHDETECT`, `MIXPASTE`, `INSERT_SILENCE`, `INSERT_SILENCE_FMT` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `STRETCH`, `PITCHDETECT`, `MIXPASTE`, `INSERT_SILENCE`, `INSERT_SILENCE_FMT` ....
    pub(in crate::app) fn control_dispatch_group_13_stretch(&mut self, cmd: &str, rest: &str, ctx: &egui::Context) -> String {
        let sel = |s: &Self| format!("{}-{}", s.selection.start(), s.selection.end());
        match cmd {
            // f127: `STRETCH ratio=<0.1-10> pitch=<semitones>` (Process › Stretch and Pitch on the
            // selection, the whole file when none; the result is selected) and `PITCHDETECT`
            // (median fundamental of the selection, in Hz).
            "STRETCH" => {
                let (mut ratio, mut pitch) = (1.0f64, 0.0f64);
                for kv in rest.split_whitespace() {
                    match kv.split_once('=') {
                        Some(("ratio", v)) => ratio = v.parse().unwrap_or(f64::NAN),
                        Some(("pitch", v)) => pitch = v.parse().unwrap_or(f64::NAN),
                        _ => return "ERR STRETCH ratio=<0.1-10> pitch=<semitones>".to_string(),
                    }
                }
                if self.saving.is_some() {
                    return "ERR wait for the save to finish".to_string();
                }
                if self.running.is_some() {
                    return "ERR wait for the background job to finish, or cancel it".to_string();
                }
                let sel_range = self.selection_range();
                let Some(editor) = self.editor.as_mut() else { return "ERR no file is open".to_string() };
                match editor.stretch_pitch(ratio, pitch, sel_range) {
                    Ok(out) => {
                        self.selection = Selection { anchor: out.selection.start as usize, head: out.selection.end as usize };
                        self.error = None;
                        self.notice = out.message;
                        if out.doc_changed {
                            self.rebuild(ctx);
                        }
                        format!("OK selection={} changed={}", sel(self), u8::from(out.doc_changed))
                    }
                    Err(e) => {
                        let why = format!("Stretch and Pitch: {e}");
                        log::warn!(target: "wavcraft", "{why}");
                        self.error = Some(why.clone());
                        format!("ERR {why}")
                    }
                }
            }
            "PITCHDETECT" => {
                let sel_range = self.selection_range();
                let Some(editor) = self.editor.as_ref() else { return "ERR no file is open".to_string() };
                match wavcraft_core::timepitch::detect_pitch(editor.history.current(), sel_range) {
                    Ok(Some(hz)) => {
                        self.notice = Some(format!("Pitch {hz:.1} Hz"));
                        format!("OK hz={hz:.2}")
                    }
                    Ok(None) => "OK hz=none".to_string(),
                    Err(e) => format!("ERR {e}"),
                }
            }
            // Edit › Mix Paste (see `mixpaste::parse` for the settings).
            "MIXPASTE" => match mixpaste::parse(rest) {
                Ok(req) => match self.run_mix_paste(req, ctx) {
                    Ok(()) => format!("OK selection={}", sel(self)),
                    Err(e) => format!("ERR {e}"),
                },
                Err(e) => format!("ERR {e}"),
            },
            "INSERT_SILENCE" => match rest.trim().parse::<f64>() {
                Ok(secs) if secs.is_finite() && secs > 0.0 => {
                    let rate = self.editor.as_ref().map_or(0, |e| e.history.current().sample_rate());
                    match silence_frames(secs, rate) {
                        Err(why) => format!("ERR {why}"),
                        Ok(frames) => match self.run_insert_silence(frames, ctx) {
                            None => format!("OK selection={}", sel(self)),
                            Some(e) => format!("ERR {e}"),
                        },
                    }
                }
                _ => "ERR INSERT_SILENCE <seconds>, above 0".to_string(),
            },
            // The same, with the length written in the chosen time format (A146).
            "INSERT_SILENCE_FMT" => {
                let rate = self.editor.as_ref().map_or(0, |e| e.history.current().sample_rate());
                match self.time_format.parse_with(rest, rate, &self.tempo).filter(|f| *f > 0) {
                    Some(frames) => match self.run_insert_silence(frames as u64, ctx) {
                        None => format!("OK selection={}", sel(self)),
                        Some(e) => format!("ERR {e}"),
                    },
                    None => format!("ERR INSERT_SILENCE_FMT <length>, above 0, written as {}", self.time_format.menu()),
                }
            }
            // Jump to time: the cursor goes to the typed time (clamped to the file) (A104).
            "GOTO" => {
                let rate = self.editor.as_ref().map_or(0, |e| e.history.current().sample_rate());
                match (self.time_format.parse_with(rest, rate, &self.tempo), self.editor.is_some()) {
                    (Some(frame), true) => {
                        self.goto_frame(frame);
                        format!("OK cursor={}", self.selection.start())
                    }
                    (_, false) => "ERR no file is open".to_string(),
                    (None, _) => format!("ERR GOTO <time>, written as {}", self.time_format.menu()),
                }
            }
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
