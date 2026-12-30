//! Control-channel dispatch handlers for `TRANSCRIPT`.

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `TRANSCRIPT`.
    pub(in crate::app) fn control_dispatch_group_01_transcript(&mut self, rest: &str, ctx: &egui::Context) -> String {
        {
            let mut args = rest.split_whitespace();
            match args.next().unwrap_or("") {
                // `TRANSCRIPT export txt|srt <path>`: the document's transcript as text or SRT,
                // written atomically to `path` (no dialog; L5.6).
                "export" => {
                    let fmt = args.next().unwrap_or("");
                    let path = rest.trim().strip_prefix("export").map_or("", str::trim).strip_prefix(fmt).map_or("", str::trim);
                    if !matches!(fmt, "txt" | "srt") || path.is_empty() {
                        "ERR TRANSCRIPT export txt|srt <path>".to_string()
                    } else {
                        match self.transcript_export_text(fmt == "srt").and_then(|text| self.write_transcript_export(Path::new(path), &text)) {
                            Ok(()) => "OK".to_string(),
                            Err(why) => format!("ERR {why}"),
                        }
                    }
                }
                "run" => match self.run_action(ActionId::TranscriptRun, ctx) {
                    Ok(_) => "OK".to_string(),
                    Err(e) => format!("ERR {e}"),
                },
                "confirm" => match args.next().unwrap_or("") {
                    "yes" => {
                        if self.transcript_confirm != Some(true) {
                            return "ERR no model download confirmation pending".to_string();
                        }
                        let Some(editor) = self.editor.as_ref() else {
                            self.transcript_confirm = Some(false);
                            return "ERR no file is open".to_string();
                        };
                        self.transcript_confirm = Some(false);
                        self.transcript_run.start_with_download(editor.history.current().clone(), self.doc_id, editor.history.current_id(), ctx);
                        "OK".to_string()
                    }
                    "no" => {
                        if self.transcript_confirm != Some(true) {
                            return "ERR no model download confirmation pending".to_string();
                        }
                        self.transcript_confirm = Some(false);
                        "OK".to_string()
                    }
                    _ => "ERR TRANSCRIPT confirm yes|no".to_string(),
                },
                "cancel" => {
                    self.transcript_run.cancel();
                    "OK".to_string()
                }
                "state" => {
                    self.poll_transcript();
                    let running = u8::from(self.transcript_run.running());
                    let (words, first) = match self.editor.as_ref().and_then(|e| e.history.current().transcript()) {
                        Some(t) => (t.words.len(), t.words.first().map_or_else(String::new, |w| format!(" first={}-{}", w.start, w.end))),
                        None => (0, String::new()),
                    };
                    let current = if self.transcript_tracked {
                        format!(" current={}", self.transcript_current.map_or_else(|| "-".to_string(), |i| i.to_string()))
                    } else {
                        String::new()
                    };
                    let confirm = match self.transcript_confirm {
                        Some(true) => " confirm=1",
                        Some(false) => " confirm=0",
                        None => "",
                    };
                    format!("OK{confirm} running={running} words={words}{first}{current}")
                }
                "click" => {
                    let Some(i) = args.next().and_then(|w| w.parse::<usize>().ok()) else {
                        return "ERR TRANSCRIPT click <i>".to_string();
                    };
                    self.transcript_click(i)
                }
                "select" => {
                    let Some(first) = args.next().and_then(|w| w.parse::<usize>().ok()) else {
                        return "ERR TRANSCRIPT select <i> <j>".to_string();
                    };
                    let Some(last) = args.next().and_then(|w| w.parse::<usize>().ok()) else {
                        return "ERR TRANSCRIPT select <i> <j>".to_string();
                    };
                    self.transcript_select(first, last)
                }
                // `TRANSCRIPT lane`: the transcript lane's pixel width used for the last layout
                // and the word boxes the visible frames give it (L2.6). The width is the stored
                // one, so the query works with no drawing yet.
                "lane" => self.transcript_lane_reply(),
                // `TRANSCRIPT find <text>` (L5.5): the query's match count, and the panel's
                // query set to it, so the matches are highlighted. The text runs to the line's
                // end, so a phrase can hold spaces.
                "find" => {
                    let query = rest.trim().strip_prefix("find").map_or("", str::trim);
                    self.transcript_find(query)
                }
                _ => "ERR TRANSCRIPT run|confirm yes|no|cancel|state|click <i>|select <i> <j>|lane|find <text>|export txt|srt <path>".to_string(),
            }
        }
    }
}
