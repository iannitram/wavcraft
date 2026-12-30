//! Control-channel dispatch handlers for `CHECK`, `FILLERS`, `UI`, `RUN_SCRIPT`, `EPISODEMAP`.

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `CHECK`, `FILLERS`, `UI`, `RUN_SCRIPT`, `EPISODEMAP`.
    pub(in crate::app) fn control_dispatch_group_02_check(&mut self, cmd: &str, rest: &str, ctx: &egui::Context) -> String {
        match cmd {
            "CHECK" => match rest.trim() {
                "run" => match self.run_action(ActionId::EpisodeCheck, ctx) {
                    Ok(_) => "OK".to_string(),
                    Err(e) => format!("ERR {e}"),
                },
                "cancel" => {
                    self.check_run.cancel();
                    "OK".to_string()
                }
                "state" => {
                    let running = u8::from(self.check_run.running());
                    let progress = (self.check_run.progress() * 100.0).round() as u32;
                    let findings = self.check_run.report_for(self.doc_id).map_or(0, |r| r.findings.len());
                    let stale = self.check_run.stale_for(self.doc_id, self.editor.as_ref().map(|e| e.history.current()));
                    let row = self.check_row.map_or_else(|| "-".to_string(), |r| r.to_string());
                    format!("OK running={running} progress={progress} findings={findings} stale={} row={row}", u8::from(stale))
                }
                "list" => {
                    let Some(doc) = self.doc.as_ref() else {
                        return "ERR CHECK list|click needs a file open".to_string();
                    };
                    let Some(report) = self.check_run.report_for(self.doc_id) else {
                        return "ERR CHECK list|click needs a finished check".to_string();
                    };
                    let rows = wavcraft_core::check::list::rows(report, doc.sample_rate());
                    let items =
                        rows.iter().enumerate().map(|(i, row)| format!("{i},{},{},{}", row.kind, row.range.start, row.range.end)).collect::<Vec<_>>();
                    if items.is_empty() { "OK rows=0".to_string() } else { format!("OK rows={} {}", items.len(), items.join(";")) }
                }
                command if command == "click" || command.starts_with("click ") => {
                    let row_index = command.strip_prefix("click ").and_then(|value| value.trim().parse::<usize>().ok());
                    self.select_and_play_finding("click", row_index)
                }
                command if command == "fix" || command.starts_with("fix ") => {
                    let row_index = command.strip_prefix("fix ").and_then(|value| value.trim().parse::<usize>().ok());
                    self.check_fix(row_index, ctx)
                }
                command if command == "ab" || command.starts_with("ab ") => self.check_ab(command.trim_start_matches("ab")),
                command if command == "pin" || command.starts_with("pin ") => {
                    let row_index = command.strip_prefix("pin ").and_then(|value| value.trim().parse::<usize>().ok());
                    self.select_and_play_finding("pin", row_index)
                }
                "summary" => {
                    let Some(editor) = self.editor.as_ref() else {
                        return "ERR CHECK summary needs a file open".to_string();
                    };
                    let Some(checked) = self.check_run.checked_for(self.doc_id) else {
                        return "ERR CHECK summary needs a finished check".to_string();
                    };
                    let current = editor.history.current();
                    let loudness = if Arc::ptr_eq(current, &checked.state) {
                        checked.loudness
                    } else {
                        match wavcraft_core::loudness::measure(current, 0..current.len_frames(), &AtomicBool::new(false), &mut |_| {}) {
                            Ok(m) => m,
                            Err(e) => return format!("ERR {e}"),
                        }
                    };
                    let channels = current.channel_count();
                    let mp3 = Mp3Options { bitrate_kbps: self.mp3_bitrate, mono: self.mp3_mono };
                    wavcraft_core::check::summary::Summary::new(&loudness, channels, &checked.report).control_line(mp3, channels)
                }
                command if command == "verify" || command.starts_with("verify ") => {
                    let path = command.strip_prefix("verify").map(str::trim).filter(|p| !p.is_empty());
                    let Some(path) = path else {
                        return "ERR CHECK verify <mp3>".to_string();
                    };
                    match wavcraft_core::check::verify_export(Path::new(path)) {
                        Ok(v) => format!("OK lufs={:.2} peak={:.2} pass={}", v.integrated_lufs, v.true_peak_dbtp, u8::from(v.pass)),
                        Err(_) => "ERR CHECK verify <mp3>".to_string(),
                    }
                }
                _ => "ERR CHECK run|cancel|state|list|summary|click <row>|fix <row>|ab before|after|pin <row>|verify <mp3>".to_string(),
            },
            "FILLERS" => self.control_fillers(rest, ctx),
            "UI" => self.control_ui(rest, ctx),
            "RUN_SCRIPT" => {
                let path = rest.trim();
                if path.is_empty() {
                    return "ERR RUN_SCRIPT <path>".to_string();
                }
                match self.run_script(Path::new(path), ctx) {
                    Ok(n) => format!("OK replaced={n}"),
                    Err(e) => format!("ERR {e}"),
                }
            }
            "EPISODEMAP" => {
                // The Episode Map as the navigator last painted it: its columns and how many are each
                // class, the markers it drew, and each point marker's tick in thousandths of the strip.
                let count = |class: Class| self.map_classes.iter().filter(|&&c| c == class).count();
                let ticks = self.map_ticks.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
                let pin_spans = self.map_pin_spans.iter().map(|&(a, b)| format!("{a}-{b}")).collect::<Vec<_>>().join(",");
                format!(
                    "OK cols={} silence={} speech={} loud={} markers={} ticks={} pins={} pin_spans={}",
                    self.map_classes.len(),
                    count(Class::Silence),
                    count(Class::Speech),
                    count(Class::Loud),
                    self.map_markers,
                    ticks,
                    self.map_pins,
                    pin_spans
                )
            }
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
