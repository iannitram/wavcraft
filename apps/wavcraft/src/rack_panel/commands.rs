//! Control commands (`RACK` and `PRESET`) and preset slot helpers for [`RackPanel`].

use wavcraft_core::effects;
use wavcraft_core::presets::RACK;

use crate::effect_dialog::EffectDialog;

use super::RackPanel;

impl RackPanel {
    /// `RACK` without Apply (the app handles that): returns the reply line.
    pub fn command(&mut self, rest: &str) -> String {
        let mut words = rest.split_whitespace();
        let result = match words.next() {
            None => Ok(()),
            Some("set") => self.cmd_set(rest.trim_start().strip_prefix("set").unwrap_or("").trim_start()),
            Some("power") => match (words.next(), words.next()) {
                (Some(which), Some(state @ ("on" | "off"))) => {
                    let on = state == "on";
                    if which == "master" {
                        self.config.power = on;
                        Ok(())
                    } else {
                        slot_number(which).and_then(|n| self.config.set_slot_power(n, on))
                    }
                }
                _ => Err("RACK power <slot|master> on|off".to_string()),
            },
            Some(key @ ("in" | "out" | "mix")) => match words.next().map(str::parse::<f64>) {
                Some(Ok(v)) => match key {
                    "in" => self.config.set_input_db(v),
                    "out" => self.config.set_output_db(v),
                    _ => self.config.set_mix(v),
                },
                _ => Err(format!("RACK {key} <number>")),
            },
            Some(other) => Err(format!("unknown RACK command {other:?}")),
        };
        match result {
            Ok(()) => format!("OK {}", self.config.describe()),
            Err(why) => format!("ERR {why}"),
        }
    }

    fn cmd_set(&mut self, args: &str) -> Result<(), String> {
        let (slot, rest) = args.split_once(char::is_whitespace).ok_or("RACK set <slot> <effect|none> [key=value ...]")?;
        let slot = slot_number(slot)?;
        if rest.trim().starts_with(wavcraft_core::vst3::PREFIX) {
            // `vst3:<name>`: a hosted plugin; the name may have spaces.
            return self.config.set_slot(slot, rest.trim(), None);
        }
        let (name, params) = rest.trim().split_once(char::is_whitespace).unwrap_or((rest.trim(), ""));
        let name = name.strip_prefix("effect.").unwrap_or(name);
        if name == "none" || name == "-" {
            return self.config.clear_slot(slot);
        }
        let e = effects::find(name).ok_or_else(|| format!("no effect named {name:?}"))?;
        let values = effects::parse_params(e, params)?;
        self.config.set_slot(slot, name, Some(values))
    }

    /// `PRESET save|load|delete|list <effect|rack> [name]`, against the rack and the open dialog.
    pub fn preset(&mut self, rest: &str, dialog: &mut Option<EffectDialog>) -> String {
        let mut w = rest.trim().splitn(3, char::is_whitespace);
        let (Some(verb), Some(kind)) = (w.next(), w.next()) else { return "ERR PRESET save|load|delete|list <effect|rack> [name]".to_string() };
        let name = w.next().unwrap_or("").trim().to_string();
        let kind = kind.strip_prefix("effect.").unwrap_or(kind);
        let reply = self.preset_cmd(verb, kind, &name, dialog);
        self.note = reply.clone();
        reply
    }

    pub(super) fn preset_cmd(&mut self, verb: &str, kind: &str, name: &str, dialog: &mut Option<EffectDialog>) -> String {
        let r: Result<String, String> = (|| {
            let presets = self.presets()?.clone();
            match (verb, kind) {
                ("list", k) => Ok(format!("OK {}", presets.list(k)?.join("; "))),
                ("delete", k) => presets.delete(k, name).map(|()| format!("OK deleted {name:?}")),
                ("save", RACK) => presets.save_rack(name, &self.config).map(|()| format!("OK saved rack {name:?}")),
                ("load", RACK) => {
                    self.config = presets.load_rack(name)?;
                    Ok(format!("OK loaded rack {name:?}"))
                }
                ("save", id) => {
                    let params = self.effect_settings(id, dialog.as_ref())?;
                    presets.save_effect(id, name, &params).map(|()| format!("OK saved {id} {name:?}"))
                }
                ("load", id) => {
                    let params = presets.load_effect(id, name)?;
                    self.put_effect_settings(id, params, dialog)?;
                    Ok(format!("OK loaded {id} {name:?}"))
                }
                _ => Err("PRESET save|load|delete|list <effect|rack> [name]".to_string()),
            }
        })();
        r.unwrap_or_else(|why| format!("ERR {why}"))
    }

    /// The settings of `id` to save: the open dialog's when it is for that effect, else the first
    /// rack slot holding it.
    fn effect_settings(&self, id: &str, dialog: Option<&EffectDialog>) -> Result<Vec<f64>, String> {
        if let Some(d) = dialog.filter(|d| d.effect().id() == id) {
            return Ok(d.values.clone());
        }
        self.config
            .slots
            .iter()
            .find(|s| s.effect.as_deref() == Some(id))
            .map(|s| s.params.clone())
            .ok_or_else(|| format!("{id} is not in the rack or an open dialog: nothing to save"))
    }

    /// Where loaded settings go: the open dialog when it is for that effect, else the first
    /// slot holding it, else the first empty slot.
    fn put_effect_settings(&mut self, id: &str, params: Vec<f64>, dialog: &mut Option<EffectDialog>) -> Result<(), String> {
        if let Some(d) = dialog.as_mut().filter(|d| d.effect().id() == id) {
            d.values = params;
            return Ok(());
        }
        let slot = self
            .config
            .slots
            .iter()
            .position(|s| s.effect.as_deref() == Some(id))
            .or_else(|| self.config.slots.iter().position(|s| s.effect.is_none()))
            .ok_or("the rack is full")?;
        self.config.set_slot(slot, id, Some(params))
    }
}

fn slot_number(text: &str) -> Result<usize, String> {
    match text.parse::<usize>() {
        Ok(n) if n >= 1 => Ok(n - 1),
        _ => Err(format!("{text:?} is not a slot number (1 and up)")),
    }
}
