//! Control-channel dispatch handlers for `XMP`, `META`, `METASET`, `CHNAME`, `CLIP` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `XMP`, `META`, `METASET`, `CHNAME`, `CLIP` ....
    pub(in crate::app) fn control_dispatch_group_16_xmp(&mut self, cmd: &str, rest: &str, ctx: &egui::Context) -> String {
        match cmd {
            // META get [field] | META set <field> <value>: the metadata of the current step.
            // XMP get [<ns>:<prop>] | XMP set <ns>:<prop> <value>: the XMP packet of the current step (f62).
            "XMP" => {
                let (verb, rest) = rest.split_once(' ').unwrap_or((rest, ""));
                let Some(editor) = self.editor.as_ref() else { return "ERR no file is open".to_string() };
                let meta = &editor.history.current().source().meta;
                match (verb, rest.trim()) {
                    ("get", "") => {
                        let props = meta.xmp.as_ref().map(|x| x.properties()).unwrap_or_default();
                        let status = match (&meta.xmp_problem, &meta.xmp) {
                            (Some(_), _) => "malformed",
                            (None, Some(_)) => "ok",
                            _ => "none",
                        };
                        let list: Vec<String> = props
                            .iter()
                            .map(|p| {
                                format!("{}:{}{}={}", p.ns, p.name, if p.known { "" } else { "?" }, meta::escape_lines(&p.value).replace(' ', "_"))
                            })
                            .collect();
                        format!("OK status={status} props={} {}", props.len(), list.join(" ")).trim_end().to_string()
                    }
                    ("get", key) => match meta.get(&format!("xmp:{key}")) {
                        Some(v) if meta.xmp.as_ref().and_then(|x| x.split_key(key).ok().and_then(|(n, p)| x.get(&n, &p))).is_some() => {
                            format!("OK {}", meta::escape_lines(&v))
                        }
                        Some(_) => "ERR no such XMP property".to_string(),
                        None => format!("ERR {key:?} is not <namespace>:<property>"),
                    },
                    ("set", args) => {
                        let (key, value) = args.split_once(' ').unwrap_or((args, ""));
                        match self.apply_metadata(&[(format!("xmp:{key}"), meta::unescape_lines(value))]) {
                            Ok(changed) => format!("OK changed={}", u8::from(changed)),
                            Err(e) => format!("ERR {e}"),
                        }
                    }
                    _ => "ERR XMP get [<ns>:<prop>] | XMP set <ns>:<prop> <value>".to_string(),
                }
            }
            "META" => {
                let (verb, rest) = rest.split_once(' ').unwrap_or((rest, ""));
                let Some(editor) = self.editor.as_ref() else { return "ERR no file is open".to_string() };
                let meta = &editor.history.current().source().meta;
                match (verb, rest.trim()) {
                    ("get", "") => format!("OK {}", meta.summary()),
                    ("get", field) => match meta.get(field) {
                        Some(v) => format!("OK {}", meta::escape_lines(&v)),
                        None => format!("ERR no metadata field {field:?}"),
                    },
                    ("set", args) => {
                        let (field, value) = args.split_once(' ').unwrap_or((args, ""));
                        match self.apply_metadata(&[(field.to_string(), meta::unescape_lines(value))]) {
                            Ok(changed) => format!("OK changed={}", u8::from(changed)),
                            Err(e) => format!("ERR {e}"),
                        }
                    }
                    // META filter <text>: the rows whose name, label or value contains the text; also sets the panel's filter (f98).
                    ("filter", text) => {
                        let hits = wavcraft_core::meta_view::filter_rows(wavcraft_core::meta_view::rows(meta), text);
                        let names: Vec<String> = hits.iter().map(|r| r.key.replace(' ', "_")).collect();
                        self.meta_filter = text.to_string();
                        format!("OK {} {}", names.len(), names.join(" "))
                    }
                    _ => "ERR META get [field] | META set <field> <value> | META filter <text>".to_string(),
                }
            }
            "METASET" => self.metaset_command(rest),
            // CHNAME get | CHNAME set <ch> <name>: channel names (<ch> counts from 1); one undo step.
            "CHNAME" => {
                let (verb, rest) = rest.split_once(' ').unwrap_or((rest, ""));
                let Some(editor) = self.editor.as_ref() else { return "ERR no file is open".to_string() };
                match verb {
                    "get" => format!(
                        "OK {}",
                        editor
                            .history
                            .current()
                            .source()
                            .meta
                            .chnames
                            .iter()
                            .map(|n| meta::escape_lines(n).replace(' ', "_"))
                            .collect::<Vec<_>>()
                            .join(" ")
                    ),
                    "set" => {
                        let (ch, name) = rest.trim_start().split_once(' ').unwrap_or((rest.trim(), ""));
                        match ch.parse::<usize>() {
                            Ok(n) => match self.apply_metadata(&[(format!("chname.{n}"), name.to_string())]) {
                                Ok(changed) => format!("OK changed={}", u8::from(changed)),
                                Err(e) => format!("ERR {e}"),
                            },
                            Err(_) => "ERR CHNAME set <channel from 1> <name>".to_string(),
                        }
                    }
                    _ => "ERR CHNAME get | CHNAME set <channel from 1> <name>".to_string(),
                }
            }
            "CLIP" if rest.starts_with("edit") => self.control_edit_clip(rest, ctx),
            "SESSION" if rest.trim() == "return" => match self.return_to_session(ctx) {
                Ok(s) => s,
                Err(e) => format!("ERR {e}"),
            },
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
