//! Serialisation and parsing of effect and rack preset files.

use crate::effects::{self, Effect};
use crate::rack::{RackConfig, SlotConfig};

pub(super) fn effect_text<'a>(ids: impl Iterator<Item = &'a str>, params: &[f64]) -> String {
    ids.zip(params).map(|(k, v)| format!("{k}={v}\n")).collect()
}

pub(super) fn parse_effect(effect: &dyn Effect, text: &str) -> Result<Vec<f64>, String> {
    effects::parse_params(effect, &text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" "))
}

pub(super) fn rack_text(rack: &RackConfig) -> String {
    let mut text =
        format!("power={}\ninput_db={}\noutput_db={}\nmix={}\n", if rack.power { "on" } else { "off" }, rack.input_db, rack.output_db, rack.mix_pct);
    for s in &rack.slots {
        match s.effect.as_deref().and_then(effects::find) {
            None => text.push_str("slot=- off\n"),
            Some(e) => {
                text.push_str(&format!("slot={} {}", e.id(), if s.enabled { "on" } else { "off" }));
                for (p, v) in e.parameters().iter().zip(&s.params) {
                    text.push_str(&format!(" {}={v}", p.id));
                }
                text.push('\n');
            }
        }
    }
    text
}

pub(super) fn parse_rack(name: &str, text: &str) -> Result<RackConfig, String> {
    let mut rack = RackConfig::new();
    rack.slots.clear();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (key, value) = line.split_once('=').ok_or_else(|| format!("preset {name:?}: cannot read {line:?}"))?;
        let number = |v: &str| v.trim().parse::<f64>().map_err(|_| format!("preset {name:?}: {key} = {v:?} is not a number"));
        match key {
            "power" => rack.power = value.trim() == "on",
            "input_db" => rack.set_input_db(number(value)?)?,
            "output_db" => rack.set_output_db(number(value)?)?,
            "mix" => rack.set_mix(number(value)?)?,
            "slot" => rack.slots.push(parse_slot(value).map_err(|e| format!("preset {name:?}: {e}"))?),
            _ => return Err(format!("preset {name:?}: unknown line {line:?}")),
        }
    }
    if rack.slots.is_empty() || rack.slots.len() > 16 {
        return Err(format!("preset {name:?} has {} slots", rack.slots.len()));
    }
    Ok(rack)
}

fn parse_slot(value: &str) -> Result<SlotConfig, String> {
    let mut words = value.split_whitespace();
    let (Some(id), Some(power)) = (words.next(), words.next()) else { return Err(format!("slot {value:?}: write <effect|-> <on|off> ...")) };
    let enabled = power == "on";
    if id == "-" {
        return Ok(SlotConfig::empty());
    }
    let e = effects::find(id).ok_or_else(|| format!("no effect named {id:?}"))?;
    let rest: Vec<&str> = words.collect();
    let params = effects::parse_params(e, &rest.join(" "))?;
    Ok(SlotConfig { effect: Some(id.to_string()), params, enabled })
}
