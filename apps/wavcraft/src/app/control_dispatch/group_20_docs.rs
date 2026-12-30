//! Control-channel dispatch handlers for `DOCS`, `NEWDOC`, `FILES`, `RECENT`, `IMPORT` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `DOCS`, `NEWDOC`, `FILES`, `RECENT`, `IMPORT` ....
    pub(in crate::app) fn control_dispatch_group_20_docs(&mut self, cmd: &str, rest: &str, ctx: &egui::Context) -> String {
        match cmd {
            // The open documents, in the order opened, and the current one.
            "DOCS" => {
                let n = self.docs.len(self.editor.is_some());
                let mut out = format!("OK count={n} current={}", self.docs.current());
                for i in 0..n {
                    let (name, unsaved, frames) = self.doc_info(i);
                    out.push_str(&format!(" | {i} unsaved={} frames={frames} {name}", u8::from(unsaved)));
                }
                out
            }
            // A new empty document: `NEWDOC rate=48000 ch=2 bits=32` (all optional; bits 16, 24, 32 float).
            "NEWDOC" => {
                let mut d = NewAudio::default();
                let mut bad = None;
                for kv in rest.split_whitespace() {
                    match kv.split_once('=') {
                        Some(("rate", v)) => d.rate = v.parse().unwrap_or(0),
                        Some(("ch", v)) => d.channels = v.parse().unwrap_or(0),
                        Some(("bits", v)) => d.bits = v.parse().unwrap_or(0),
                        _ => bad = Some(kv),
                    }
                }
                match bad {
                    Some(kv) => format!("ERR NEWDOC rate=<hz> ch=<n> bits=<16|24|32>, not {kv:?}"),
                    None => match self.new_audio_file(d.rate, d.channels, d.bits, ctx) {
                        Ok(()) => format!("OK count={} current={}", self.docs.len(true), self.docs.current()),
                        Err(e) => format!("ERR {e}"),
                    },
                }
            }
            "FILES" => self.files_request(rest),
            "RECENT" => self.recent_request(rest),
            // Add a file to the Files panel without opening it (f63).
            "IMPORT" if !rest.is_empty() => match self.import_file(PathBuf::from(rest)) {
                Ok(()) => format!("OK listed={} open={}", self.imports.len(), self.docs.len(self.editor.is_some())),
                Err(e) => format!("ERR {e}"),
            },
            "SWITCH" => match rest.trim().parse::<usize>().map_err(|_| "SWITCH <index>, from DOCS".to_string()).and_then(|i| self.switch_doc(i)) {
                Ok(()) => format!("OK current={}", self.docs.current()),
                Err(e) => format!("ERR {e}"),
            },
            // Close the current document; with unsaved changes `ERR …` unless `CLOSE discard`.
            "CLOSE" if self.unsaved() && rest != "discard" => "ERR unsaved changes: SAVE first, or CLOSE discard".to_string(),
            "CLOSE" if self.editor.is_none() => "ERR no file is open".to_string(),
            "CLOSE" if rest != "discard" && self.close_blocked().is_some() => format!("ERR {}", self.close_blocked().unwrap_or_default()),
            "CLOSE" if self.discard_blocked().is_some() => format!("ERR {}", self.discard_blocked().unwrap_or_default()),
            "CLOSE" => {
                self.remove_current();
                format!("OK count={}", self.docs.len(self.editor.is_some()))
            }
            // The zoom and scroll, for scripted checks: the start frame and frames per pixel.
            "VIEWPORT" => {
                let mut it = rest.split_whitespace().map(str::parse::<f64>);
                match (it.next(), it.next(), self.doc.as_ref().map(Document::frames)) {
                    (Some(Ok(start)), Some(Ok(fpp)), Some(frames)) if start.is_finite() && fpp.is_finite() && fpp > 0.0 => {
                        self.view = Viewport { start, frames_per_px: fpp };
                        self.view.clamp(self.editor_width.max(1.0), frames);
                        format!("OK view={:.3}+{:.6}", self.view.start, self.view.frames_per_px)
                    }
                    _ => "ERR VIEWPORT <start frame> <frames per pixel>, with a file open".to_string(),
                }
            }
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
