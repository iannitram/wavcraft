//! Control-channel dispatch handlers for `RECORD`, `I18N`, `QUIT`.

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `RECORD`, `I18N`, `QUIT`.
    pub(in crate::app) fn control_dispatch_group_22_record(&mut self, cmd: &str, rest: &str, ctx: &egui::Context) -> String {
        match cmd {
            // A plain QUIT refuses with unsaved changes; `QUIT discard` closes anyway.
            // RECORD start [rate=48000 ch=1 bits=24] [inputs=1,2,3,4] [max=<s>] [in=<s>|at=<unix s>] | quick | pause | resume | cancel | stop
            "RECORD" => {
                let (verb, args) = rest.split_once(' ').unwrap_or((rest, ""));
                match verb {
                    "start" => {
                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                        let parsed = crate::recording::parse_start_args(args, now);
                        self.rec.monitor_override = parsed.as_ref().ok().and_then(|(_, o)| o.monitor);
                        match parsed {
                            Ok((f, o)) if o.delay_secs.is_some_and(|d| d > 0) => {
                                match self.rec.arm(f, std::time::Duration::from_secs(o.delay_secs.unwrap_or(0)), o.max_secs) {
                                    Ok(()) => format!("OK armed in={}", o.delay_secs.unwrap_or(0)),
                                    Err(e) => format!("ERR {e}"),
                                }
                            }
                            Ok((f, o)) if o.mode.is_some() => {
                                let mode = o.mode.unwrap_or(RecMode::Insert);
                                match self.start_recording_into(f, mode, o.target.unwrap_or_default(), o.preroll_ms.unwrap_or(DEFAULT_PREROLL_MS)) {
                                    Ok(path) => format!("OK path={}", path.display()),
                                    Err(e) => format!("ERR {e}"),
                                }
                            }
                            Ok((f, o)) => match self.start_recording_max(f, o.max_secs) {
                                Ok(path) => format!("OK path={}", path.display()),
                                Err(e) => format!("ERR {e}"),
                            },
                            Err(e) => format!("ERR {e}"),
                        }
                    }
                    "quick" => match self.quick_record() {
                        Ok(path) => format!("OK path={}", path.display()),
                        Err(e) => format!("ERR {e}"),
                    },
                    "pause" | "resume" => {
                        if !self.rec.is_active() {
                            "ERR not recording".to_string()
                        } else if self.rec.set_paused(verb == "pause") {
                            "OK".to_string()
                        } else {
                            format!("ERR already {}", if verb == "pause" { "paused" } else { "recording" })
                        }
                    }
                    "cancel" if self.rec.disarm() => "OK".to_string(),
                    "cancel" => "ERR nothing is waiting to start".to_string(),
                    "stop" => match self.finish_recording(true, ctx) {
                        Some(t) if t.error.is_none() => format!("OK frames={} dropped={} path={}", t.frames, t.dropped_frames, t.path.display()),
                        Some(t) => format!("ERR the take stopped early: {} (kept at {})", t.error.unwrap_or_default(), t.path.display()),
                        None => "ERR not recording".to_string(),
                    },
                    _ => "ERR RECORD start [rate=48000 ch=1 bits=24] [inputs=1,2,3,4] [max=<s>] [in=<s>|at=<unix s>] | quick | pause | resume | cancel | stop"
                        .to_string(),
                }
            }
            // `I18N missing` lists the keys the current language lacks; `I18N get <key>` is a key's text now.
            "I18N" => match rest.split_once(' ').unwrap_or((rest, "")) {
                ("missing", "") => {
                    let m = i18n::missing();
                    format!("OK {} {}", m.len(), m.join(","))
                }
                ("get", key) if !key.is_empty() => format!("OK {}", i18n::tr(key)),
                _ => "ERR I18N missing | I18N get <key>".to_string(),
            },
            "QUIT" if self.any_unsaved() && rest != "discard" => "ERR unsaved changes: SAVE first, or QUIT discard".to_string(),
            "QUIT" => {
                self.finish_recording(false, ctx);
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                "OK".to_string()
            }
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
