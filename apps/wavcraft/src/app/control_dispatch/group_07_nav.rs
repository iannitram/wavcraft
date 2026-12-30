//! Control-channel dispatch handlers for `NAV`, `AMPSCALE`, `ZOOMPRESET`, `CHANNEL`, `OPEN_MANY` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `NAV`, `AMPSCALE`, `ZOOMPRESET`, `CHANNEL`, `OPEN_MANY` ....
    pub(in crate::app) fn control_dispatch_group_07_nav(&mut self, cmd: &str, rest: &str, line: &str, ctx: &egui::Context) -> String {
        let sel = |s: &Self| format!("{}-{}", s.selection.start(), s.selection.end());
        match cmd {
            // Set the visible range the way the zoom navigator does, in frames.
            "NAV" => {
                let mut it = rest.split_whitespace().map(str::parse::<f64>);
                let frames = self.doc.as_ref().map_or(0, Document::frames);
                match (it.next(), it.next()) {
                    (Some(Ok(a)), Some(Ok(b))) if frames > 0 && a.is_finite() && b > a => {
                        let width = self.editor_width.max(1.0);
                        self.view.set_range(a, b, width, frames);
                        format!("OK view={}", self.view_text())
                    }
                    _ => "ERR NAV <start> <end>, in frames, with a file open".to_string(),
                }
            }
            // Choose the amplitude ruler's scale (the ruler's context menu does the same).
            "AMPSCALE" => match AmpScale::parse(rest) {
                Some(scale) => {
                    self.set_amp_scale(scale);
                    format!("OK ampscale={}", scale.name())
                }
                None => "ERR AMPSCALE db|percent|samples|normalized".to_string(),
            },
            // Zoom to Time slots: `ZOOMPRESET set <n>` stores the current view's time in slot n
            // (1-5); `ZOOMPRESET get <n>` reports it in seconds.
            "ZOOMPRESET" => {
                let mut it = rest.split_whitespace();
                let slot = it.nth(1).and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=wavcraft_core::view::ZOOM_SLOTS).contains(n));
                match (rest.split_whitespace().next(), slot) {
                    (Some("set"), Some(n)) => match self.set_zoom_slot(n - 1) {
                        Ok(secs) => format!("OK slot={n} secs={secs:.4}"),
                        Err(e) => format!("ERR {e}"),
                    },
                    (Some("get"), Some(n)) => format!("OK slot={n} secs={:.4}", self.settings.zoom_presets.0[n - 1]),
                    _ => "ERR ZOOMPRESET set|get <1-5>".to_string(),
                }
            }
            // Turn a channel on or off for edits (the amplitude ruler's buttons), 0-based.
            "CHANNEL" => match rest.split_once(' ') {
                Some(("toggle", n)) => match n.trim().parse::<u8>() {
                    Ok(ch) => {
                        // The channels edits act on, as a list (`-` with no file).
                        let active = |app: &WaveApp| {
                            app.editor.as_ref().map_or("-".to_string(), |e| {
                                e.channels.active(e.history.current().channel_count()).iter().map(usize::to_string).collect::<Vec<_>>().join(",")
                            })
                        };
                        let before = active(self);
                        match self.run_action(ActionId::ToggleChannel(ch), ctx) {
                            Ok(_) if active(self) != before => format!("OK enabled={}", active(self)),
                            Ok(_) => "ERR the channel did not change: at least one channel stays enabled".to_string(),
                            Err(why) => format!("ERR {why}"),
                        }
                    }
                    Err(_) => "ERR CHANNEL toggle <n>, n counted from 0".to_string(),
                },
                _ => "ERR CHANNEL toggle <n>".to_string(),
            },
            // Several files, each its own document, opened one at a time: `OPEN_MANY <p1> <p2> ...`
            // (separated by tabs when a path has a space in it).
            "OPEN_MANY" if !rest.trim().is_empty() => {
                let paths = split_paths(rest);
                let n = paths.len();
                if let Some(why) = self.open_blocked_for(&paths) {
                    return format!("ERR {why}");
                }
                self.open_many(paths);
                format!("OK queued={n}")
            }
            // `APPEND current|new <p1> [...]`: add files to the end of the current document as one
            // undo step, or make a new document of them back to back.
            "APPEND" => {
                let (to, files) = rest.trim_start().split_once(char::is_whitespace).unwrap_or((rest.trim(), ""));
                match to {
                    "current" | "new" => match self.start_append(to == "new", split_paths(files), ctx) {
                        Ok(()) => "OK".to_string(),
                        Err(e) => format!("ERR {e}"),
                    },
                    _ => "ERR APPEND current|new <path> [<path> ...]".to_string(),
                }
            }
            // What the last Open Append / OPEN_MANY reported (empty when nothing went wrong).
            "LASTERROR" => format!("OK {}", self.error.as_deref().unwrap_or("-")),
            "SELECT" => match wavcraft_automation::Request::parse(line) {
                Ok(wavcraft_automation::Request::Select { start, end }) if start <= usize::MAX as u64 && end <= usize::MAX as u64 => {
                    let (a, b) = (start as usize, end as usize);
                    let len = self.editor.as_ref().map_or(0, |e| e.history.current().len_frames() as usize);
                    self.selection = Selection { anchor: a.min(len), head: b.min(len) };
                    format!("OK selection={}", sel(self))
                }
                Ok(_) => "ERR SELECT <start> <end>, in frames".to_string(),
                Err(e) => format!("ERR {e}"),
            },
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
