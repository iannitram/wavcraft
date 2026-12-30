//! Control-channel dispatch handlers for `PREF`, `APPEARANCE`, `AUDIOINFO`, `CHANMAP`.

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `PREF`, `APPEARANCE`, `AUDIOINFO`, `CHANMAP`.
    pub(in crate::app) fn control_dispatch_group_18_pref(&mut self, cmd: &str, rest: &str) -> String {
        match cmd {
            // `PREF get <key>` / `PREF set <key> <value>` (keys: see `settings::KEYS`). The document's
            // tempo and meter are `PREF set tempo <bpm>`, `PREF set meter <n/d>`, `PREF get tempo|meter`.
            "PREF" => {
                let (verb, args) = rest.split_once(' ').unwrap_or((rest, ""));
                let (key, value) = args.trim().split_once(' ').unwrap_or((args.trim(), ""));
                let value = value.trim();
                match (verb, key) {
                    // `PREF reset`: Restore Preference Defaults, already confirmed (the menu asks first).
                    ("reset", "") => self.reset_preferences().map_or_else(|e| format!("ERR {e}"), |m| format!("OK {m}")),
                    // `PREF show`: the session folder now and where it came from (for scripted checks).
                    ("show", "") => format!(
                        "OK session_folder={} source={:?} saved_session_folder={}",
                        self.sessions.path.display(),
                        self.sessions.source,
                        self.settings.session_folder.as_deref().map_or_else(String::new, |p| p.display().to_string())
                    ),
                    ("set", "language") if i18n::is_language(value) => {
                        self.set_language(value);
                        format!("OK language={}", i18n::language())
                    }
                    ("set", "language") => format!("ERR no language {value:?}; built in: {}", i18n::language_codes().join(", ")),
                    ("get", "language") => format!("OK language={}", i18n::language()),
                    ("set", "tempo") => match value.parse::<f64>().ok().and_then(|b| Tempo::new(b, self.tempo.numerator, self.tempo.denominator)) {
                        Some(t) => {
                            self.set_tempo(t);
                            format!("OK tempo={}", t.bpm_text())
                        }
                        None => "ERR PREF set tempo <bpm>, 20 to 400".to_string(),
                    },
                    ("set", "meter") => match Tempo::parse_meter(value).and_then(|(n, d)| Tempo::new(self.tempo.bpm, n, d)) {
                        Some(t) => {
                            self.set_tempo(t);
                            format!("OK meter={}", t.meter_text())
                        }
                        None => "ERR PREF set meter <n/d>, such as 3/4".to_string(),
                    },
                    ("get", "tempo") => format!("OK tempo={}", self.tempo.bpm_text()),
                    ("get", "meter") => format!("OK meter={}", self.tempo.meter_text()),
                    _ => match verb {
                        "get" => self.settings.get(key).map_or_else(|e| format!("ERR {e}"), |v| format!("OK {v}")),
                        "set" => self.pref_set(key, value).map_or_else(|e| format!("ERR {e}"), |()| "OK".to_string()),
                        _ => "ERR PREF get <key> | PREF set <key> <value> | PREF reset | PREF show".to_string(),
                    },
                }
            }
            // `APPEARANCE preset save|load|delete <name>`, `APPEARANCE preset list`.
            "APPEARANCE" => {
                let (what, args) = rest.split_once(' ').unwrap_or((rest, ""));
                let (verb, name) = args.trim().split_once(' ').unwrap_or((args.trim(), ""));
                match (what, verb) {
                    ("preset", "list") => format!("OK {}", self.settings.preset_names().join("|")),
                    ("preset", _) => self.preset_do(verb, name).map_or_else(|e| format!("ERR {e}"), |()| "OK".to_string()),
                    _ => "ERR APPEARANCE preset save|load|delete <name> | APPEARANCE preset list".to_string(),
                }
            }
            // The output as it is: host, buffer, channels and the maps.
            "AUDIOINFO" => {
                let p = &self.player;
                format!(
                    "OK host={} hosts={} buffer={} buffer_range={} out_channels={} output_map={} input_map={} profile={} device={}",
                    if p.host.is_empty() { "none" } else { &p.host },
                    crate::player::host_names().join("|"),
                    p.buffer.map_or("default".to_string(), |n| n.to_string()),
                    p.buffer_range.map_or("unknown".to_string(), |(a, b)| format!("{a}-{b}")),
                    p.out_channels,
                    self.settings.output_map,
                    self.settings.input_map,
                    self.profiles.active.as_deref().unwrap_or("none"),
                    p.device
                )
            }
            // `CHANMAP out <file ch> <output ch|off>`, `CHANMAP in <input ch> <record ch|off>`
            // (channels count from 1), `CHANMAP reset`, or `CHANMAP` alone to show both maps.
            "CHANMAP" => {
                let words: Vec<&str> = rest.split_whitespace().collect();
                let number = |w: &str| w.parse::<usize>().ok().filter(|n| *n >= 1);
                let result = match words.as_slice() {
                    [] => Ok(()),
                    ["reset"] => self.pref_set("output_map", "").and_then(|()| self.pref_set("input_map", "")),
                    [dir @ ("out" | "in"), from, to] => match (number(from), *to == "off" || *to == "0" || number(to).is_some()) {
                        (Some(f), true) => {
                            let (key, map) =
                                if *dir == "out" { ("output_map", &self.settings.output_map) } else { ("input_map", &self.settings.input_map) };
                            let text = map_text_with(map, f - 1, number(to).map(|t| t - 1), 0);
                            self.pref_set(key, &text)
                        }
                        _ => Err("channels count from 1; the target may be off".to_string()),
                    },
                    _ => Err("CHANMAP out <file ch> <output ch|off> | CHANMAP in <input ch> <record ch|off> | CHANMAP reset".to_string()),
                };
                match result {
                    Ok(()) => format!("OK output_map={} input_map={}", self.settings.output_map, self.settings.input_map),
                    Err(e) => format!("ERR {e}"),
                }
            }
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
