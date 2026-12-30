//! Control-channel dispatch handlers for `ACTION`, `PANELMENU`, `METADATA`, `PANELS`, `GESTURE` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `ACTION`, `PANELMENU`, `METADATA`, `PANELS`, `GESTURE` ....
    pub(in crate::app) fn control_dispatch_group_08_action(&mut self, cmd: &str, rest: &str) -> String {
        let sel = |s: &Self| format!("{}-{}", s.selection.start(), s.selection.end());
        match cmd {
            // Window › <panel>: `window.toggle.<id>`, `window.show.<id>`, `window.hide.<id>`.
            "ACTION" if rest.starts_with("window.") => {
                let mut next = self.panels.clone();
                match next.apply_action(rest.trim()) {
                    Some(Ok(_)) => {
                        let ids: Vec<&str> =
                            panels::REGISTRY.iter().map(|p| p.id).filter(|id| next.is_shown(id) != self.panels.is_shown(id)).collect();
                        for id in ids {
                            self.set_panel(id, next.is_shown(id));
                        }
                        format!("OK selection={} changed=0 {}", sel(self), self.panels.report())
                    }
                    Some(Err(e)) => format!("ERR {e}"),
                    None => format!("ERR no action named {rest:?}"),
                }
            }
            // A panel's ≡ menu: `PANELMENU <panel> list` → `OK items=close,maximize,… maximized=<id|none>`;
            // `PANELMENU <panel> run <item>` → `OK maximized=<id|none> <panels report>`.
            "PANELMENU" => {
                let mut it = rest.split_whitespace();
                let (panel, verb, item) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next());
                let maximized = |s: &Self| -> String { s.layout.maximized(&s.panels).unwrap_or("none").to_string() };
                match (verb, item) {
                    _ if panels::by_id(panel).is_none() => format!("ERR no panel with the id {panel:?}"),
                    ("list", None) => {
                        let ids: Vec<&str> = panels::menu(panel, self.layout.maximized(&self.panels) == Some(panel)).iter().map(|i| i.id).collect();
                        format!("OK items={} maximized={}", ids.join(","), maximized(self))
                    }
                    ("run", Some(item)) => match self.run_panel_item(panel, item) {
                        Ok(()) => format!(
                            "OK maximized={} confirm_clear_history={} {}",
                            maximized(self),
                            u8::from(self.confirm_clear_history),
                            self.panels.report()
                        ),
                        Err(e) => format!("ERR {e}"),
                    },
                    _ => "ERR PANELMENU <panel> list | PANELMENU <panel> run <item>".to_string(),
                }
            }
            // The Metadata Display dialog: `METADATA` reports the fields shown; `METADATA set a,b`
            // chooses them; `METADATA open` shows the dialog.
            "METADATA" => {
                let (verb, arg) = rest.split_once(char::is_whitespace).map_or((rest.trim(), ""), |(v, a)| (v, a.trim()));
                match verb {
                    "" => format!("OK fields={} dialog={}", self.metadata.report(), u8::from(self.metadata_dialog)),
                    "open" => {
                        self.metadata_dialog = true;
                        "OK".to_string()
                    }
                    "set" => {
                        let ids: Vec<&str> = arg.split(',').map(str::trim).filter(|v| !v.is_empty() && *v != "none").collect();
                        match ids.iter().find(|i| MetadataField::from_id(i).is_none()) {
                            Some(bad) => format!("ERR no metadata field {bad:?}"),
                            None => {
                                for &f in MetadataField::ALL {
                                    self.set_metadata_field(f, ids.contains(&f.id()));
                                }
                                format!("OK fields={}", self.metadata.report())
                            }
                        }
                    }
                    _ => "ERR METADATA [open | set <field,field,…|none>]".to_string(),
                }
            }
            // Which panels are shown: `OK waveform=1 spectral=1 history=0`.
            "PANELS" => self.panels_report(),
            "GESTURE" => self.control_gesture(rest),
            // The snap step a selection gesture calls, for scripted checks: `SNAP <frame> [frames_per_px]`
            // (the view's zoom when omitted); the selection's edges are the extra targets.
            "SNAP" => {
                let mut it = rest.split_whitespace();
                let frame = it.next().and_then(|f| f.parse::<u64>().ok());
                let fpp = it.next().map_or(Some(self.view.frames_per_px), |f| f.parse::<f64>().ok());
                match (frame, fpp, self.editor.as_ref()) {
                    (Some(frame), Some(fpp), Some(e)) => {
                        let targets = [self.selection.start() as u64, self.selection.end() as u64];
                        format!("OK frame={}", self.snap_at(e, frame, fpp, &targets))
                    }
                    _ => "ERR SNAP <frame> [frames_per_px], with a file open".to_string(),
                }
            }
            // The step a ruler gesture calls, for scripted checks: `SNAP_FRAME <frame>`.
            "SNAP_FRAME" => match rest.trim().parse::<usize>() {
                Ok(f) => format!("OK frame={}", self.snap_gesture(f)),
                Err(_) => "ERR SNAP_FRAME <frame>".to_string(),
            },
            "SELECT_TIME" => {
                let rate = self.editor.as_ref().map_or(0, |e| e.history.current().sample_rate());
                let (fmt, tempo) = (self.time_format, self.tempo);
                let mut it = rest.split_whitespace().map(|t| fmt.parse_with(t, rate, &tempo));
                match (it.next(), it.next(), it.next()) {
                    (Some(Some(a)), Some(Some(b)), None) => {
                        let len = self.editor.as_ref().map_or(0, |e| e.history.current().len_frames() as usize);
                        self.selection = Selection { anchor: a.min(len), head: b.min(len) };
                        format!("OK selection={}", sel(self))
                    }
                    _ => format!("ERR SELECT_TIME <start> <end>, each written as {} (no spaces inside a time)", self.time_format.menu()),
                }
            }
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
