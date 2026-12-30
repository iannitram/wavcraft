//! Control-channel dispatch handlers for `SELBOX`, `MONITORS`, `WORKSPACES`, `WORKSPACE`, `PANEL` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `SELBOX`, `MONITORS`, `WORKSPACES`, `WORKSPACE`, `PANEL` ....
    pub(in crate::app) fn control_dispatch_group_09_selbox(&mut self, cmd: &str, rest: &str, line: &str, ctx: &egui::Context) -> String {
        let sel = |s: &Self| format!("{}-{}", s.selection.start(), s.selection.end());
        match cmd {
            // `SELBOX <start|end|duration> <time>`: types a time into a Selection box through the
            // panel's own code (`apply_panel_box`), the time written in the chosen time format.
            "SELBOX" => {
                let Some((rate, frames)) =
                    self.editor.as_ref().map(|e| (e.history.current().sample_rate(), e.history.current().len_frames() as usize))
                else {
                    return "ERR no file is open".to_string();
                };
                let (box_word, value) = rest.trim().split_once(char::is_whitespace).map_or((rest.trim(), ""), |(b, v)| (b, v.trim()));
                let name = match box_word {
                    "start" => Some("sel_start"),
                    "end" => Some("sel_end"),
                    "duration" => Some("sel_len"),
                    _ => None,
                };
                let (fmt, tempo) = (self.time_format, self.tempo);
                match (name, fmt.parse_with(value, rate, &tempo)) {
                    (Some(name), Some(frame)) => {
                        let width = self.editor_width.max(1.0);
                        self.apply_panel_box(name, frame, frames, width);
                        format!("OK selection={}", sel(self))
                    }
                    _ => format!("ERR SELBOX <start|end|duration> <time>, written as {}", fmt.menu()),
                }
            }
            // `MONITORS` | `MONITORS simulate <name>:<x>,<y>,<w>,<h>[;…]` (the first is the primary;
            // floating windows on a monitor that is not listed move onto the primary) | `MONITORS real`.
            "MONITORS" => match rest.split_once(char::is_whitespace).map_or((rest, ""), |(v, a)| (v, a.trim())) {
                ("", _) => self.monitors_report(),
                ("simulate", list) => match monitors::parse(list) {
                    Ok(m) => {
                        self.monitors = Some(m);
                        self.reconcile_floats();
                        self.save_panels();
                        self.monitors_report()
                    }
                    Err(e) => format!("ERR {e}"),
                },
                ("real", _) => {
                    self.monitors = None;
                    self.monitors_report()
                }
                _ => "ERR MONITORS | MONITORS simulate <name>:<x>,<y>,<w>,<h>[;…] | MONITORS real".to_string(),
            },
            // `WORKSPACES` lists them; `WORKSPACE save|switch|reset|delete <name>`.
            "WORKSPACES" => self.workspaces_report(),
            "WORKSPACE" => match self.workspace_command(rest) {
                Ok(()) => self.workspaces_report(),
                Err(e) => format!("ERR {e}"),
            },
            // `PANEL move <id> <left|right|bottom>`, `PANEL maximize <id>` (again to restore),
            // `PANEL close <id>`, `PANEL activate <id>`.
            "PANEL" => match self.layout.apply_command(&mut self.panels, rest) {
                Ok(()) => {
                    self.save_panels();
                    self.panels_report()
                }
                Err(e) => format!("ERR {e}"),
            },
            // The spectrum's peaks: `FREQ [fft=4096] [window=hann] [start end]`.
            "FREQ" => match &self.editor {
                Some(e) => freq_panel::control(e.history.current(), e.channels, self.selection_range(), rest),
                None => "ERR no file open".to_string(),
            },
            // `DIVIDER drag <zone> <dx> <dy>`, `DIVIDER corner <dx> <dy> [left|right]`,
            // `DIVIDER reset <zone>` (f89): what dragging and double-clicking the dividers do.
            "DIVIDER" => {
                let win = self.window_size(ctx);
                match self.layout.divider_command(&self.panels, win, rest) {
                    Ok(()) => {
                        self.save_panels();
                        self.panels_report()
                    }
                    Err(e) => format!("ERR {e}"),
                }
            }
            "ACTION" => match wavcraft_automation::Request::parse(line) {
                Ok(wavcraft_automation::Request::Action(name)) => match actions::id_by_name(&name) {
                    Some(id) => match if matches!(id, ActionId::CopyToNew | ActionId::PasteToNew | ActionId::CloseAll | ActionId::SaveAll) {
                        self.run_doc_action(id, ctx, false)
                    } else {
                        self.run_action(id, ctx)
                    } {
                        Ok(changed) => format!("OK selection={} changed={}", sel(self), u8::from(changed)),
                        Err(e) => format!("ERR {e}"),
                    },
                    None => format!("ERR no action named {name:?}"),
                },
                Err(e) => format!("ERR {e}"),
                _ => "ERR ACTION <name>".to_string(),
            },
            // Press a shortcut: `KEY Ctrl+Z` runs what the table binds it to, as the key would.
            // (Open is refused: it would wait for a file dialog nobody can answer.)
            "KEY" => match self.keymap.resolve_text(rest) {
                Ok(Command::Open) => "ERR file.open opens a dialog: use OPEN <path>".to_string(),
                Ok(command) => match self.run_command(command, ctx) {
                    Ok(changed) => format!("OK command={} selection={} changed={}", command.name(), sel(self), u8::from(changed)),
                    Err(e) => format!("ERR {e}"),
                },
                Err(e) => format!("ERR {e}"),
            },
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
