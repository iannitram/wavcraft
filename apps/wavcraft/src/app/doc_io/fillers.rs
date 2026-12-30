//! Control-channel filler-word detection and removal handler.

use crate::app::*;

impl WaveApp {
    /// The `FILLERS` control verb (see `control_request`).
    pub(in crate::app) fn control_fillers(&mut self, rest: &str, ctx: &egui::Context) -> String {
        use wavcraft_core::transcript::{self, filler};
        if self.saving.is_some() {
            return "ERR wait for the save to finish".to_string();
        }
        let bad = "ERR FILLERS list|remove all|<i,j>|shorten <ms>".to_string();
        let mut args = rest.split_whitespace();
        match args.next().unwrap_or("") {
            "list" => {
                if args.next().is_some() {
                    return bad;
                }
                let Some(editor) = self.editor.as_ref() else { return "ERR no file is open".to_string() };
                let doc = editor.history.current();
                let Some(t) = doc.transcript() else { return "OK fillers=0 pauses=0".to_string() };
                let fillers = filler::fillers(t, &filler::DEFAULT_FILLERS).len();
                let pauses = filler::pauses(t, filler::default_pause_frames(doc.sample_rate())).len();
                format!("OK fillers={fillers} pauses={pauses}")
            }
            "remove" => {
                let Some(editor) = self.editor.as_ref() else { return "ERR no file is open".to_string() };
                let doc = editor.history.current();
                let all = doc.transcript().map_or_else(Vec::new, |t| filler::fillers(t, &filler::DEFAULT_FILLERS));
                let chosen: Vec<usize> = match args.next().unwrap_or("") {
                    "all" => all.clone(),
                    "" => return bad,
                    spec => {
                        let mut out = Vec::new();
                        for part in spec.split(',') {
                            match part.parse::<usize>() {
                                Ok(i) if i < all.len() => out.push(all[i]),
                                _ => return bad,
                            }
                        }
                        out
                    }
                };
                if args.next().is_some() {
                    return bad;
                }
                let mut distinct = chosen.clone();
                distinct.sort_unstable();
                distinct.dedup();
                let removed = distinct.len();
                let edit = match transcript::delete_fillers(doc, &chosen, editor.crossfades, "Remove Fillers") {
                    Ok(e) => e,
                    Err(e) => return format!("ERR {e}"),
                };
                if !edit.is_noop() {
                    if let Some(editor) = self.editor.as_mut() {
                        editor.history.push_edit(edit);
                    }
                    self.rebuild(ctx);
                }
                format!("OK removed={removed}")
            }
            "shorten" => {
                let Some(ms) = args.next().and_then(|w| w.parse::<u64>().ok()) else { return bad };
                if args.next().is_some() {
                    return bad;
                }
                let Some(editor) = self.editor.as_ref() else { return "ERR no file is open".to_string() };
                let doc = editor.history.current();
                let rate = doc.sample_rate();
                let keep_frames = ms.saturating_mul(u64::from(rate)) / 1000;
                let pauses = doc.transcript().map_or_else(Vec::new, |t| filler::pauses(t, filler::default_pause_frames(rate)));
                let cuts = filler::plan_shortens(&pauses, keep_frames);
                if cuts.is_empty() {
                    return format!("ERR no pause is longer than {ms} ms");
                }
                let removed_frames: u64 = cuts.iter().map(|c| c.end - c.start).sum();
                let edit = match transcript::delete_ranges(doc, &cuts, editor.crossfades, "Shorten Pauses") {
                    Ok(e) => e,
                    Err(e) => return format!("ERR {e}"),
                };
                if !edit.is_noop() {
                    if let Some(editor) = self.editor.as_mut() {
                        editor.history.push_edit(edit);
                    }
                    self.rebuild(ctx);
                }
                format!("OK removed_frames={removed_frames}")
            }
            _ => bad,
        }
    }
}
