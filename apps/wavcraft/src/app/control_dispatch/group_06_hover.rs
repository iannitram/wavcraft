//! Control-channel dispatch handlers for `HOVER`, `HOLD_BUSY`, `OPEN`, `OPEN_PICK`, `OPEN_ANSWER` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `HOVER`, `HOLD_BUSY`, `OPEN`, `OPEN_PICK`, `OPEN_ANSWER` ....
    pub(in crate::app) fn control_dispatch_group_06_hover(&mut self, cmd: &str, rest: &str, line: &str, ctx: &egui::Context) -> String {
        match cmd {
            // The pointer readout at pixel (x, y) from the editor's top-left corner (A079).
            "HOVER" => {
                let mut it = rest.split_whitespace().map(str::parse::<f32>);
                match (it.next(), it.next()) {
                    // No arguments: the editor's size and view, so a script can work out where to point.
                    (None, _) => match &self.editor_layout {
                        Some(l) => format!(
                            "OK width={} height={} ruler={} wave={} spectrum={} channels={} start={} frames_per_px={}",
                            l.width,
                            l.height,
                            l.ruler_height,
                            u8::from(l.show_waveform),
                            u8::from(l.show_spectrum),
                            l.channels,
                            self.view.start,
                            self.view.frames_per_px
                        ),
                        None => "ERR no file is shown yet".to_string(),
                    },
                    (Some(Ok(x)), Some(Ok(y))) => self.hover_at(x, y),
                    _ => "ERR HOVER <x_px> <y_px>, from the editor's top-left corner".to_string(),
                }
            }
            // Test hook: count as busy (open or save running) for <ms>. Fake input only.
            "HOLD_BUSY" if std::env::var_os("WAVCRAFT_FAKE_INPUT").is_some() => match rest.trim().parse::<u64>() {
                Ok(ms) => {
                    self.test_busy_until = Some(Instant::now() + std::time::Duration::from_millis(ms));
                    "OK".to_string()
                }
                Err(_) => "ERR HOLD_BUSY <ms>".to_string(),
            },
            "OPEN" => match wavcraft_automation::Request::parse(line) {
                Ok(wavcraft_automation::Request::Open(path)) => match self.open_blocked_for(std::slice::from_ref(&path)) {
                    Some(why) => format!("ERR {why}"),
                    None => {
                        self.scripted_open(path, ctx);
                        "OK".to_string()
                    }
                },
                Err(e) => format!("ERR {e}"),
                _ => "ERR OPEN <path>".to_string(),
            },
            // OPEN_PICK <p1> [...]: what Ctrl+O and a drop do (issue #366): with unsaved edits the
            // open waits behind the prompt, answered by OPEN_ANSWER. Paths split as OPEN_MANY's.
            "OPEN_PICK" if !rest.trim().is_empty() => {
                let paths = split_paths(rest);
                let n = paths.len();
                if let Some(why) = self.open_blocked_for(&paths) {
                    return format!("ERR {why}");
                }
                self.request_open(paths);
                format!("OK queued={n} prompt={}", u8::from(self.open_prompt))
            }
            // OPEN_ANSWER save|discard|cancel: answers the open prompt (see request_open).
            "OPEN_ANSWER" => match self.answer_open_prompt(rest.trim(), ctx) {
                Ok(()) => format!("OK prompt={}", u8::from(self.open_prompt)),
                Err(e) => format!("ERR {e}"),
            },
            // IMPORT_RAW <path> rate=<hz> ch=<n> fmt=<s16le|s24be|f32le|u8|...> [offset=<bytes>]
            "IMPORT_RAW" => match parse_import_raw(rest) {
                Ok((path, spec)) => match self.open_blocked() {
                    Some(why) => format!("ERR {why}"),
                    None => {
                        self.open_as(path, Some(spec), ctx);
                        "OK".to_string()
                    }
                },
                Err(e) => format!("ERR {e}"),
            },
            // Insert › Audio from File at the cursor (or over the selection); poll STATE until busy=0.
            "INSERT_FILE" if !rest.is_empty() => match self.insert_file(PathBuf::from(rest), ctx) {
                Ok(()) => "OK".to_string(),
                Err(e) => format!("ERR {e}"),
            },
            "INSERT_FILE" => "ERR INSERT_FILE <path>".to_string(),
            "PLAYBACK" => self.playback_request(rest),
            // Which channels edits act on: `CHANNELS all` or `CHANNELS 0,2,5` (0-based).
            "CHANNELS" => match self.editor.as_mut() {
                Some(e) => {
                    let n = e.history.current().channel_count();
                    let mask = if rest.trim() == "all" {
                        Some(wavcraft_core::ChannelMask::ALL)
                    } else {
                        rest.split(',')
                            .map(|t| t.trim().parse::<usize>().ok().filter(|c| *c < n))
                            .try_fold(wavcraft_core::ChannelMask::NONE, |m, c| c.map(|c| m.with(c)))
                    };
                    match mask.filter(|m| *m != wavcraft_core::ChannelMask::NONE) {
                        Some(m) => {
                            e.channels = m;
                            "OK".to_string()
                        }
                        None => format!("ERR CHANNELS all | <0-based channel>,… below {n}"),
                    }
                }
                None => "ERR CHANNELS needs a file open".to_string(),
            },
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
