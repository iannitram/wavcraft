//! Control-channel dispatch handlers for `AUDIOPROFILE`, `DEVICES`, `JOB`, `MIXDOWN`, `SAVE_CANCEL` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `AUDIOPROFILE`, `DEVICES`, `JOB`, `MIXDOWN`, `SAVE_CANCEL` ....
    pub(in crate::app) fn control_dispatch_group_19_audioprofile(&mut self, cmd: &str, rest: &str, ctx: &egui::Context) -> String {
        match cmd {
            // `AUDIOPROFILE list` / `AUDIOPROFILE simulate <devices...>` (treat these names as the
            // devices on offer, as when an interface is plugged in or out).
            "AUDIOPROFILE" => {
                let words: Vec<String> = rest.split_whitespace().map(String::from).collect();
                match words.first().map(String::as_str) {
                    Some("list") => format!(
                        "OK active={} count={} setups={}",
                        self.profiles.active.as_deref().unwrap_or("none"),
                        self.profiles.profiles.len(),
                        self.profiles.profiles.iter().map(|p| format!("{}={}", p.key, p.label.replace(' ', "_"))).collect::<Vec<_>>().join(";")
                    ),
                    Some("simulate") if words.len() > 1 => {
                        self.profile_rx = None;
                        let names: Vec<String> = words[1..].iter().map(|w| w.replace('_', " ")).collect();
                        let outcome = self.activate_setup(&names, &names);
                        format!("OK outcome={outcome:?} active={}", self.profiles.active.as_deref().unwrap_or("none"))
                    }
                    _ => "ERR AUDIOPROFILE list | AUDIOPROFILE simulate <device names...> (_ stands for a space)".to_string(),
                }
            }
            // The devices the system offers, and the one the player is on.
            "DEVICES" => {
                let d = crate::player::list_devices(self.settings.audio_host.clone());
                format!("OK output={} input={} playing_on={}", d.output.join("|"), d.input.join("|"), self.player.device)
            }
            // Test-only slow job (roadmap B003): `JOB testslow <ms per 64K-frame chunk>` copies the
            // selection (the whole file with none) on the worker, so progress and Cancel can
            // be driven; `JOB cancel` stops it.
            "JOB" => match rest.split_whitespace().collect::<Vec<_>>().as_slice() {
                ["testslow", ms] => match ms.parse::<u64>() {
                    Ok(ms) => match self.start_test_job(ms, ctx) {
                        Ok(()) => "OK".to_string(),
                        Err(e) => format!("ERR {e}"),
                    },
                    Err(_) => "ERR JOB testslow <milliseconds per chunk>".to_string(),
                },
                ["cancel"] => match &self.running {
                    Some(r) => {
                        r.job.cancel();
                        "OK".to_string()
                    }
                    None => "ERR no job is running".to_string(),
                },
                _ => "ERR JOB testslow <ms> | JOB cancel".to_string(),
            },
            "MIXDOWN" => {
                let (mut selected, mut norm) = (false, None);
                for w in rest.split_whitespace() {
                    match w.split_once('=') {
                        None if w == "selected" => selected = true,
                        Some(("normalize", v)) => match v.parse::<f32>() {
                            Ok(db) => norm = Some(db),
                            Err(_) => return "ERR usage: MIXDOWN [selected] [normalize=<dB, 0 or lower>]".to_string(),
                        },
                        _ => return "ERR usage: MIXDOWN [selected] [normalize=<dB, 0 or lower>]".to_string(),
                    }
                }
                match self.start_mixdown(selected, norm, ctx) {
                    Ok(()) => "OK".to_string(),
                    Err(e) => format!("ERR {e}"),
                }
            }
            "SAVE_CANCEL" => match &self.saving {
                Some(Saving { cancel: Some(cancel), .. }) => {
                    cancel.store(true, Ordering::Relaxed);
                    "OK".to_string()
                }
                Some(_) => "ERR this save cannot be cancelled (only a WAV save of the whole file can)".to_string(),
                None => "ERR no save is running".to_string(),
            },
            // `OPEN_CANCEL`: the status bar's Cancel for a file that is opening (A1.6).
            "OPEN_CANCEL" => {
                if self.opening.is_some() {
                    self.cancel_opening();
                    "OK".to_string()
                } else {
                    "ERR no file is opening".to_string()
                }
            }
            // `EXPORT_RANGES <folder> [pattern=<p>]`: every range marker as its own WAV (f79).
            "EXPORT_RANGES" => {
                let (folder, pattern) = match rest.split_once(" pattern=") {
                    Some((f, p)) => (f.trim(), p.trim()),
                    None => (rest.trim(), DEFAULT_RANGE_PATTERN),
                };
                if folder.is_empty() {
                    "ERR EXPORT_RANGES <folder> [pattern=<p>]".to_string()
                } else {
                    match self.start_export_ranges(ctx, PathBuf::from(folder), pattern.to_string(), false) {
                        Ok(()) => "OK".to_string(),
                        Err(e) => format!("ERR {e}"),
                    }
                }
            }
            "BATCH" => self.batch.control(rest, &self.sessions.path, ctx),
            "SPECTRAL" => self.control_spectral(rest),
            "STATUSBAR" => self.control_statusbar(rest),
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
