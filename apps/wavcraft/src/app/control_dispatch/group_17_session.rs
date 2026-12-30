//! Control-channel dispatch handlers for `SESSION`, `TRACK`, `CLIP`, `CLIPTYPE`, `CLIPPROP` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `SESSION`, `TRACK`, `CLIP`, `CLIPTYPE`, `CLIPPROP` ....
    pub(in crate::app) fn control_dispatch_group_17_session(&mut self, cmd: &str, rest: &str, _line: &str) -> String {
        match cmd {
            "SESSION" | "TRACK" | "CLIP" | "CLIPTYPE" | "CLIPPROP" | "VIEW" | "SMARKER" | "SPLAY" | "SSTOP" | "SREC" | "PUNCH" | "MASTER"
            | "AUTO" => {
                if cmd == "VIEW" {
                    self.cdv.show = false;
                }
                self.mtv.control(cmd, rest, self.doc.as_ref())
            }
            "CD" => {
                let current = self.editor.as_ref().map(|e| e.history.current().clone());
                let sessions = self.sessions.path.clone();
                self.cdv.control(rest, current, &sessions)
            }
            "MIXER" if matches!(rest.trim(), "show" | "hide") => {
                self.show_mixer = rest.trim() == "show";
                self.workbench_center_tab = if self.show_mixer { WorkbenchCenterTab::Mixer } else { WorkbenchCenterTab::Editor };
                "OK".to_string()
            }
            "MIXER" => self.mixer.control(rest, self.mtv.mt.as_mut().map(|m| &mut m.session)),
            // f26: the bars as numbers; `METERS PUSH <l> <r>` feeds the tap as the audio callback
            // would (linear peaks), for a run without an output device; `METERS RESET` clears the lights.
            "METERS" => {
                let mut words = rest.split_whitespace();
                match words.next() {
                    Some("PUSH") => match (words.next().map(str::parse::<f32>), words.next().map(str::parse::<f32>)) {
                        (Some(Ok(l)), Some(Ok(r))) => self.player.push_levels([l, r]),
                        _ => return "ERR METERS PUSH <left> <right>, linear peaks".to_string(),
                    },
                    Some("RESET") => self.meters.levels.reset_clip(),
                    Some("show") => match words.next() {
                        Some("0") if words.next().is_none() => self.set_show_levels(false),
                        Some("1") if words.next().is_none() => self.set_show_levels(true),
                        _ => return "ERR METERS show <0|1>".to_string(),
                    },
                    Some(_) => return "ERR METERS [PUSH <l> <r> | RESET]".to_string(),
                    None => {}
                }
                let (peaks, energy) = self.meter_peaks();
                self.meters.update(peaks, energy);
                format!(
                    "{} view={} armed={} input_open={}",
                    meters_ui::readings_line(&self.meters.levels, &self.meters.rms),
                    if self.meters.input_view { "input" } else { "output" },
                    u8::from(self.meter_input),
                    u8::from(self.input.is_open())
                )
            }
            // f26: loudness of the selection (the whole file when none), or of `<start> <end>` frames.
            "LOUDNESS" => {
                let Some(e) = &self.editor else { return "ERR LOUDNESS needs a file".to_string() };
                let state = e.history.current().clone();
                let len = state.len_frames();
                let mut it = rest.split_whitespace().map(str::parse::<u64>);
                let (range, scope) = match (it.next(), it.next()) {
                    (Some(Ok(a)), Some(Ok(b))) => (a..b, "range"),
                    (None, _) if self.selection.is_empty() => (0..len, "file"),
                    (None, _) => (self.selection.start() as u64..self.selection.end() as u64, "selection"),
                    _ => return "ERR LOUDNESS [<start> <end>], in frames".to_string(),
                };
                match wavcraft_core::loudness::measure(&state, range, &AtomicBool::new(false), &mut |_| {}) {
                    Ok(m) => format!("OK scope={scope} {}", m.line()),
                    Err(e) => format!("ERR {e}"),
                }
            }
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
