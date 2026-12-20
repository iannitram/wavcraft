use std::ops::Range;

use wavcraft_core::{actions, effects};

use super::{Headless, Session};
use crate::{Backend, Request};

/// `a-b`, as `STATE` and the edit replies write a selection.
fn span(r: &Range<u64>) -> String {
    format!("{}-{}", r.start, r.end)
}

/// The range a request acts on: the selection, or for an effect with no selection the whole
/// file (the window does the same: `EFFECT` runs "on the selection, the whole file when none").
fn target(s: &Session, whole_when_empty: bool) -> Range<u64> {
    if whole_when_empty && s.selection.is_empty() { 0..s.editor.history.current().len_frames() } else { s.selection.clone() }
}

/// The one-shot effect (`actions::ONE_SHOT`: reverse, the fades) named `name` without its
/// `effect.` prefix, as the window's `EFFECT` verb finds it.
fn one_shot_effect(name: &str) -> Option<actions::ActionId> {
    actions::ONE_SHOT.iter().find(|a| a.name.strip_prefix("effect.") == Some(name)).map(|a| a.id)
}

impl Backend for Headless {
    fn execute(&mut self, req: &Request) -> Result<String, String> {
        match req {
            Request::Open(path) => {
                self.open(path)?;
                Ok(String::new())
            }
            Request::Select { start, end } => {
                let s = self.session()?;
                let len = s.editor.history.current().len_frames();
                let (a, b) = ((*start).min(len), (*end).min(len));
                s.selection = a.min(b)..a.max(b);
                Ok(format!("selection={}", span(&s.selection)))
            }
            Request::Action(name) => {
                let id = actions::id_by_name(name).ok_or_else(|| format!("no action named {name:?}"))?;
                let whole = name.starts_with("effect.");
                let s = self.session()?;
                let sel = target(s, whole);
                let outcome = s.editor.run(id, sel).map_err(|e| e.to_string())?;
                s.selection = outcome.selection.clone();
                Ok(format!("selection={} changed={}", span(&s.selection), u8::from(outcome.doc_changed)))
            }
            Request::Effect { name, args } => {
                let Some(index) = effects::all().iter().position(|e| e.id() == name) else {
                    // A one-shot (reverse, the fades) runs as `ACTION effect.<name>` does, as the
                    // window's `EFFECT` does; its settings come from elsewhere (`PARAM`), not here.
                    let id = one_shot_effect(name).ok_or_else(|| format!("no effect named {name:?}"))?;
                    if !args.trim().is_empty() {
                        return Err(format!("{name} takes no settings here: set them with PARAM"));
                    }
                    let s = self.session()?;
                    let sel = target(s, true);
                    let outcome = s.editor.run(id, sel).map_err(|e| e.to_string())?;
                    s.selection = outcome.selection.clone();
                    return Ok(format!("selection={} changed={}", span(&s.selection), u8::from(outcome.doc_changed)));
                };
                let effect = effects::all()[index];
                let params = effects::parse_params(effect, args)?;
                let s = self.session()?;
                let sel = target(s, true);
                let outcome = s.editor.run_effect(index as u16, params, sel).map_err(|e| e.to_string())?;
                s.selection = outcome.selection.clone();
                Ok(format!("selection={} changed={}", span(&s.selection), u8::from(outcome.doc_changed)))
            }
            Request::Save { path, args } => {
                self.save(path.as_deref(), args)?;
                Ok(String::new())
            }
            Request::State => {
                let s = self.session()?;
                let doc = s.editor.history.current();
                Ok(format!(
                    "frames={} channels={} rate={} selection={} busy=0",
                    doc.len_frames(),
                    doc.channel_count(),
                    doc.sample_rate(),
                    span(&s.selection)
                ))
            }
        }
    }
}
