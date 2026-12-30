//! Control-channel dispatch handlers for `CACHE`, `HISTORY`, `VIDEO`, `HISTORY_DELETE`, `HISTORY_CLEAR` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `CACHE`, `HISTORY`, `VIDEO`, `HISTORY_DELETE`, `HISTORY_CLEAR` ....
    pub(in crate::app) fn control_dispatch_group_15_cache(&mut self, cmd: &str, rest: &str, ctx: &egui::Context) -> String {
        match cmd {
            // Media and Disk Cache: `CACHE info`, `CACHE cleanup <days>` (the owner's confirmation
            // is the dialog's; a script asking is the confirmation).
            "CACHE" => {
                let mut it = rest.split_whitespace();
                match (it.next(), it.next().map(str::parse::<u32>)) {
                    (Some("info"), None) => {
                        let u = self.session_usage();
                        format!(
                            "OK sessions={} bytes={} recoverable={} stale={} removable={} removable_bytes={} keep_days={} cache_mb={} cache_default_mb={} folder={}",
                            u.sessions,
                            u.bytes,
                            u.recoverable,
                            u.stale,
                            u.removable,
                            u.removable_bytes,
                            self.settings.autosave_keep_days,
                            self.settings.cache_bytes() >> 20,
                            wavcraft_core::store::default_cache_bytes() >> 20,
                            self.sessions.path.display()
                        )
                    }
                    (Some("cleanup"), Some(Ok(days))) => {
                        let done = self.cleanup_sessions(days);
                        format!("OK removed={} freed={}", done.removed, done.freed)
                    }
                    _ => "ERR CACHE info | CACHE cleanup <days>".to_string(),
                }
            }
            // The History panel's click: go to step <index> (0 is Open).
            "HISTORY" => match (rest.trim().parse::<usize>(), self.editor.is_some()) {
                (Ok(i), true)
                    if self.saving.is_none() && self.running.is_none() && self.rec.going_into_doc().is_none() && self.integrating.is_none() =>
                {
                    if self.history_go(i, ctx) { "OK".to_string() } else { format!("ERR no step {i}") }
                }
                _ => "ERR HISTORY <step>, with a file open".to_string(),
            },
            "VIDEO" => {
                let (sub, arg) = rest.split_once(' ').unwrap_or((rest, ""));
                match sub {
                    "attach" if !arg.trim().is_empty() => match self.attach_video(PathBuf::from(arg.trim()), ctx) {
                        Ok(()) => "OK".to_string(),
                        Err(e) => format!("ERR {e}"),
                    },
                    "status" => match &self.video {
                        Some(v) => format!("OK {}", v.status.text()),
                        None => "ERR no video attached".to_string(),
                    },
                    "detach" => {
                        self.drop_video();
                        "OK".to_string()
                    }
                    _ => "ERR VIDEO attach <path> | frame <seconds> | status | detach".to_string(),
                }
            }
            // The panel's Delete State: step <index> and every later step go (0 can't).
            "HISTORY_DELETE" => match (rest.trim().parse::<usize>(), self.editor.is_some()) {
                (Ok(i), true) if self.saving.is_none() && self.running.is_none() => match self.history_delete(i, ctx) {
                    Some(n) => format!("OK removed={n}"),
                    None => format!("ERR no step {i} to delete (Open can't be)"),
                },
                _ => "ERR HISTORY_DELETE <step>, with a file open".to_string(),
            },
            // Clear History without the panel's confirmation: the current state is all that stays.
            "HISTORY_CLEAR" => match self.editor.as_mut() {
                Some(e) if self.saving.is_none() && self.running.is_none() => {
                    e.history.clear();
                    "OK".to_string()
                }
                _ => "ERR HISTORY_CLEAR, with a file open".to_string(),
            },
            // The panel's Up / Down keys.
            "HISTORY_KEY" if self.editor.is_some() && self.saving.is_none() && self.running.is_none() => match rest.trim() {
                k @ ("up" | "down") => match self.history_arrow(k == "down", ctx) {
                    Some(i) => format!("OK cursor={i}"),
                    None => "OK cursor=unchanged".to_string(),
                },
                _ => "ERR HISTORY_KEY up|down".to_string(),
            },
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
