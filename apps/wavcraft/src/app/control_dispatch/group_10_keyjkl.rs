//! Control-channel dispatch handlers for `KEYJKL`, `CONTEXTMENU`, `TOOLBAR`, `SHORTCUTS`, `SHORTCUT` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `KEYJKL`, `CONTEXTMENU`, `TOOLBAR`, `SHORTCUTS`, `SHORTCUT` ....
    pub(in crate::app) fn control_dispatch_group_10_keyjkl(&mut self, cmd: &str, rest: &str, line: &str, ctx: &egui::Context) -> String {
        let sel = |s: &Self| format!("{}-{}", s.selection.start(), s.selection.end());
        match cmd {
            // JKL shuttle: l, j, k, k+l and k+j (held until `up`).
            "KEYJKL" => {
                self.poll_transport();
                match rest.trim() {
                    "l" | "j" | "k" => self.shuttle_key(rest.trim().chars().next().unwrap_or('k'), false),
                    "k+l" | "k+j" => {
                        self.hold.ctl_nudge = true;
                        self.shuttle_key(if rest.trim() == "k+l" { 'l' } else { 'j' }, true);
                    }
                    "up" => self.release_nudge(),
                    _ => return "ERR KEYJKL l|j|k|k+l|k+j|up".to_string(),
                }
                format!("OK speed={} level={}", transport::speed_label(self.shuttle_speed()), self.transport.shuttle.level)
            }
            "CONTEXTMENU" => self.control_contextmenu(rest, ctx),
            "TOOLBAR" => self.control_toolbar(rest, ctx),
            // Minimise or restore the window (scripted checks of hidden-window behaviour).
            "SHORTCUTS" | "SHORTCUT" => self.shortcut_request(cmd, rest),
            "SHORTCUTSETS" | "SHORTCUTSET" | "KEYBOARD" => self.shortcut_set_request(cmd, rest),
            "WINDOW" => match rest {
                "minimize" => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    "OK".to_string()
                }
                "restore" => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    "OK".to_string()
                }
                _ => "ERR WINDOW minimize|restore".to_string(),
            },
            // Application settings as one file: `SETTINGS export <path>` / `SETTINGS import <path>`.
            "SETTINGS" => match rest.split_once(' ') {
                Some(("export", p)) if !p.trim().is_empty() => {
                    self.export_settings(Path::new(p.trim())).map_or_else(|e| format!("ERR {e}"), |m| format!("OK {m}"))
                }
                Some(("import", p)) if !p.trim().is_empty() => {
                    self.import_settings(Path::new(p.trim())).map_or_else(|e| format!("ERR {e}"), |m| format!("OK {m}"))
                }
                _ => "ERR SETTINGS export|import <path>".to_string(),
            },
            // Open Help › About; answers with the size of the notices it shows and the build's commit.
            "ABOUT" => {
                self.show_about = true;
                format!("OK notices_bytes={} commit={}", crate::notices::TEXT.len(), env!("WAVCRAFT_COMMIT"))
            }
            // Open Help › Keyboard Shortcuts; answers with the number of rows it lists.
            "HELP" => {
                if rest.trim() == "shortcuts" {
                    self.show_shortcuts = true;
                    format!("OK rows={}", shortcut_help_rows(cfg!(target_os = "macos")).len())
                } else {
                    "ERR HELP shortcuts".to_string()
                }
            }
            "NOISE_PRINT" if rest.trim().is_empty() => match wavcraft_core::noise::current() {
                Some(p) => format!("OK {}", Self::noise_print_summary(&p)),
                None => "OK none".to_string(),
            },
            // `NOISE_PRINT SAVE <path>` / `NOISE_PRINT LOAD <path>`: the Effects menu's Save and
            // Load Noise Print. The path is everything after the first space.
            "NOISE_PRINT" => match rest.trim().split_once(' ') {
                Some(("SAVE", p)) if !p.trim().is_empty() => {
                    self.save_noise_print(Path::new(p.trim())).map_or_else(|e| format!("ERR {e}"), |m| format!("OK {m}"))
                }
                Some(("LOAD", p)) if !p.trim().is_empty() => {
                    self.load_noise_print(Path::new(p.trim())).map_or_else(|e| format!("ERR {e}"), |m| format!("OK {m}"))
                }
                _ => "ERR NOISE_PRINT [SAVE|LOAD <path>]".to_string(),
            },
            // `EFFECT` lists the effects and their settings; `EFFECT <name> key=value ...` runs one
            // on the selection (the whole file when none), the unset keys at their defaults.
            "EFFECT" if rest.is_empty() => {
                let all: Vec<String> =
                    wavcraft_core::effects::all().iter().map(|e| format!("{} [{}]", e.id(), wavcraft_core::effects::describe(*e))).collect();
                format!("OK {}", all.join("; "))
            }
            "EFFECT" => {
                let (name, args) = match wavcraft_automation::Request::parse(line) {
                    Ok(wavcraft_automation::Request::Effect { name, args }) => (name, args),
                    Err(e) => return format!("ERR {e}"),
                    _ => return "ERR EFFECT <name>".to_string(),
                };
                match wavcraft_core::effects::all().iter().position(|e| e.id() == name.as_str()) {
                    // A one-shot (reverse, the fades) runs as `ACTION effect.<name>` does (#935).
                    None => match one_shot_effect(&name) {
                        Some(_) if !args.trim().is_empty() => {
                            format!("ERR {name} takes no settings here: set them with PARAM")
                        }
                        Some(id) => match self.run_action(id, ctx) {
                            Ok(changed) => format!("OK selection={} changed={}", sel(self), u8::from(changed)),
                            Err(e) => format!("ERR {e}"),
                        },
                        None => format!("ERR no effect named {name:?}"),
                    },
                    Some(i) => match wavcraft_core::effects::parse_params(wavcraft_core::effects::all()[i], &args) {
                        Err(e) => format!("ERR {e}"),
                        Ok(params) => match self.run_effect(i as u16, params, ctx) {
                            Ok(changed) => format!("OK selection={} changed={}", sel(self), u8::from(changed)),
                            Err(e) => format!("ERR {e}"),
                        },
                    },
                }
            }
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
