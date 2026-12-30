//! Control-channel dispatch handlers for `GENERATE_DIALOG`, `SCSOURCE`, `RACK`, `VST3`, `CONVPRESET` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `GENERATE_DIALOG`, `SCSOURCE`, `RACK`, `VST3`, `CONVPRESET` ....
    pub(in crate::app) fn control_dispatch_group_12_generate_dialog(&mut self, cmd: &str, rest: &str, ctx: &egui::Context) -> String {
        let sel = |s: &Self| format!("{}-{}", s.selection.start(), s.selection.end());
        match cmd {
            "GENERATE_DIALOG" => match rest.trim() {
                "OK" | "CANCEL" => match self.finish_effect_dialog(rest.trim() == "OK", ctx) {
                    Ok(changed) => format!("OK selection={} changed={}", sel(self), u8::from(changed)),
                    Err(e) => format!("ERR {e}"),
                },
                "PREVIEW" => match self.start_preview() {
                    Ok(frames) => format!("OK preview={frames}"),
                    Err(e) => format!("ERR {e}"),
                },
                "" => match &self.effect_dialog {
                    Some(d) => format!("OK open={} values={:?} previewing={}", d.id(), d.values, u8::from(self.previewing)),
                    None => "OK open=none".to_string(),
                },
                _ => {
                    let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                    match wavcraft_core::generate::all().iter().position(|g| g.id() == name) {
                        Some(i) if self.editor.is_some() => match wavcraft_core::generate::parse_params(wavcraft_core::generate::all()[i], args) {
                            Err(e) => format!("ERR {e}"),
                            Ok(v) => {
                                self.stop_effect_preview();
                                self.effect_dialog = EffectDialog::new_generator(i as u16, Some(v));
                                "OK".to_string()
                            }
                        },
                        _ => format!("ERR no generator named {name:?}, or no file is open"),
                    }
                }
            },
            // f102: the open document as a SoundCraft clip source, read back in bounded chunks.
            "SCSOURCE" if rest.trim() == "test" => match &self.editor {
                Some(e) => match wavcraft_core::sc_source::session_with_document(e.history.current(), "document")
                    .and_then(|(session, _)| wavcraft_core::sc_source::read_checksum(&session))
                {
                    Ok((frames, sum)) => format!("OK frames={frames} checksum={sum:016x}"),
                    Err(e) => format!("ERR {e}"),
                },
                None => "ERR no document is open".to_string(),
            },
            // The Effects Rack (f31): `RACK` says its state, `RACK set <slot> <effect|none>
            // [key=value ...]`, `RACK power <slot|master> on|off`, `RACK in|out <dB>`,
            // `RACK mix <pct>`, `RACK apply`. Slots count from 1.
            "RACK" if rest.trim() == "apply" => match self.apply_rack(ctx) {
                Ok(changed) => format!("OK selection={} changed={}", sel(self), u8::from(changed)),
                Err(e) => format!("ERR {e}"),
            },
            "RACK" => self.rack.command(rest),
            // VST3 hosting (f128): `VST3 scan` (background), `VST3 list`.
            "VST3" => self.rack.vst3_command(rest),
            // `CONVPRESET list|save|delete`: sample-type conversion presets (A161 / F3.4).
            "CONVPRESET" => {
                let (verb, arg) = rest.split_once(' ').unwrap_or((rest, ""));
                match verb {
                    "list" => format!(
                        "OK {}",
                        self.convert_presets.all().iter().map(|p| format!("{} | {}", p.name, p.settings.to_text())).collect::<Vec<_>>().join(" ; ")
                    ),
                    "save" => match arg.split_once('|') {
                        Some((name, settings)) => match ConvertSettings::parse(settings).and_then(|s| self.convert_presets.save(name, s)) {
                            Ok(()) => "OK".to_string(),
                            Err(e) => format!("ERR {e}"),
                        },
                        None => "ERR CONVPRESET save <name> | <settings>".to_string(),
                    },
                    "delete" => match self.convert_presets.delete(arg) {
                        Ok(()) => "OK".to_string(),
                        Err(e) => format!("ERR {e}"),
                    },
                    _ => "ERR CONVPRESET list | save <name> | <settings> | delete <name>".to_string(),
                }
            }
            // `PRESET save|load|delete|list <effect|rack> [name]` (F3.4).
            "PRESET" => self.rack.preset(rest, &mut self.effect_dialog),
            // Convert Sample Type with `key=value` settings (`rate=44100 channels=1 bits=16`), or
            // `preset=<name>`; it runs as a background job: poll STATE until busy=0.
            "CONVERT" => {
                let parsed = match rest.strip_prefix("preset=") {
                    Some(name) => self.convert_presets.find(name).map(|p| p.settings).ok_or_else(|| format!("no preset named {:?}", name.trim())),
                    None => ConvertSettings::parse(rest),
                };
                match parsed.and_then(|s| self.start_convert(&s, ctx)) {
                    Ok(()) => "OK".to_string(),
                    Err(e) => format!("ERR {e}"),
                }
            }
            // Interpret Sample Rate: relabel the rate, no resampling.
            "INTERPRET" => match rest.trim().parse::<u32>() {
                Ok(rate) => match self.run_interpret(rate, ctx) {
                    Ok(()) => "OK".to_string(),
                    Err(e) => format!("ERR {e}"),
                },
                Err(_) => "ERR INTERPRET <hz>".to_string(),
            },
            // A number the effects use: `PARAM amplify.db 6`, `PARAM normalize.db -1`.
            "PARAM" => {
                let mut it = rest.split_whitespace();
                match (it.next(), it.next().and_then(|v| v.parse::<f32>().ok()), self.editor.as_mut()) {
                    (Some(name), Some(v), Some(e)) => match e.set_param(name, v) {
                        Ok(()) => "OK".to_string(),
                        Err(why) => format!("ERR {why}"),
                    },
                    _ => "ERR PARAM <amplify.db|normalize.db> <number>, with a file open".to_string(),
                }
            }
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
