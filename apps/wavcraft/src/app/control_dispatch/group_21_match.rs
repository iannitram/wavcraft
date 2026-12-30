//! Control-channel dispatch handlers for `MATCH`, `SAVE`, `SAVE_SELECTION`, `EXPORT`, `SAVEOPTS` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `MATCH`, `SAVE`, `SAVE_SELECTION`, `EXPORT`, `SAVEOPTS` ....
    pub(in crate::app) fn control_dispatch_group_21_match(&mut self, cmd: &str, rest: &str, line: &str, ctx: &egui::Context) -> String {
        match cmd {
            // f33: `MATCH [target=<LUFS>] [tp=<dBTP>] [limit=on|off] [tol=<LU>] [lookahead=<ms>]
            // [release=<ms>] [preset=podcast|broadcast]`: Match Loudness on the whole file, one step.
            "MATCH" => {
                if let Some(why) = self.edit_lock() {
                    return format!("ERR {why}");
                }
                if self.running.is_some() || self.saving.is_some() {
                    return "ERR wait for the current job to finish".to_string();
                }
                let Some(e) = &mut self.editor else { return "ERR MATCH needs a file".to_string() };
                let mut t = Target::PODCAST;
                for word in rest.split_whitespace() {
                    let (k, v) = word.split_once('=').unwrap_or((word, ""));
                    let num = v.parse::<f64>();
                    match (k, num) {
                        ("preset", _) => match v {
                            "podcast" => t = Target::PODCAST,
                            "broadcast" => t = Target::BROADCAST,
                            _ => return "ERR MATCH preset=podcast|broadcast".to_string(),
                        },
                        ("target", Ok(n)) => t.lufs = n,
                        ("tp", Ok(n)) => t.max_true_peak_dbtp = n,
                        ("tol", Ok(n)) => t.tolerance_lu = n,
                        ("lookahead", Ok(n)) => t.look_ahead_ms = n,
                        ("release", Ok(n)) => t.release_ms = n,
                        ("limit", _) if v == "on" || v == "off" => t.limit = v == "on",
                        _ => return format!("ERR MATCH: cannot read {word:?}; keys target tp tol limit lookahead release preset"),
                    }
                }
                let state = e.history.current().clone();
                match wavcraft_core::match_loudness::run(&state, &t, None, &AtomicBool::new(false), &mut |_| {}) {
                    Ok(r) => {
                        let line = format!(
                            "OK gain={:.2} limited={} on_target={} before={:.2} after={:.2} true_peak={:.2} changed={}",
                            r.gain_db,
                            u8::from(r.limited),
                            u8::from(r.on_target),
                            r.before.integrated_lufs,
                            r.after.integrated_lufs,
                            r.after.true_peak_dbtp,
                            u8::from(!r.edit.is_noop())
                        );
                        if !r.edit.is_noop() {
                            e.history.push_edit(r.edit);
                            self.notice = Some(r.message);
                            self.rebuild(ctx);
                        }
                        line
                    }
                    Err(err) => format!("ERR {err}"),
                }
            }
            "SAVE" => {
                // `SAVE <path> [bits=16|24|32] [float=0|1] [aiff=..] [quality=-1..10] [meta=0|1] [bitrate=32..320] [channels=1|2]`: the options end the line.
                match wavcraft_automation::Request::parse(line) {
                    Err(e) => format!("ERR {e}"),
                    Ok(wavcraft_automation::Request::Save { path, args }) => {
                        let (ty, aiff, quality, meta) = (args.ty, args.aiff, args.quality, args.meta);
                        if let Some(q) = quality {
                            self.vorbis_quality = q;
                        }
                        if let Some(m) = meta {
                            self.set_include_meta(m);
                        }
                        if let Some(b) = args.bitrate {
                            self.mp3_bitrate = b;
                        }
                        if let Some(c) = args.channels {
                            self.mp3_mono = c == 1;
                        }
                        let to = path;
                        // `aiff=` is for this save only.
                        let kept = self.aiff_kind;
                        self.aiff_kind = aiff.unwrap_or(kept);
                        let r = self.save_with(ctx, to.is_some(), to, false, ty.or(self.save_type), ty.is_some());
                        self.aiff_kind = kept;
                        match r {
                            Ok(()) => "OK".to_string(),
                            Err(e) => format!("ERR {e}"),
                        }
                    }
                    _ => "ERR SAVE [<path>] [options]".to_string(),
                }
            }
            "SAVE_SELECTION" | "EXPORT" if !rest.is_empty() => match self.save_copy(ctx, cmd == "SAVE_SELECTION", Some(PathBuf::from(rest))) {
                Ok(()) => "OK".to_string(),
                Err(e) => format!("ERR {e}"),
            },
            "SAVE_SELECTION" | "EXPORT" => format!("ERR {cmd} <path>"),
            "SAVEOPTS" => self.control_saveopts(ctx, rest),
            "EXPORTPRESET" => self.control_export_preset(rest),
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
