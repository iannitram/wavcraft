//! Panel visibility state ([`PanelSet`]) and release-build filtering.

use super::catalog::{REGISTRY, by_id, is_closable};

/// Panels v1 rules out (docs/v1/v1.md, "Deliberately not in v1"). A release build does not
/// offer them: they are never shown, and the Window menu does not list them. Their code stays.
pub const OUT_OF_V1: &[&str] = &["freq"];

/// Which panels are shown. All start shown, except in a release build the panels in
/// [`OUT_OF_V1`] (whatever the settings file says: it keeps the user's own choice for the rest).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelSet {
    shown: Vec<bool>,
    /// Whether this is a release build (the out-of-v1 panels are not offered).
    release: bool,
}

impl Default for PanelSet {
    fn default() -> Self {
        PanelSet::for_build(!cfg!(debug_assertions))
    }
}

impl PanelSet {
    /// Every panel shown, for a release build or a debug build (`release`). The out-of-v1 panels
    /// are not offered in a release build.
    pub fn for_build(release: bool) -> PanelSet {
        PanelSet { shown: vec![true; REGISTRY.len()], release }
    }

    /// Whether this build offers the panel at all: false for an out-of-v1 panel in a release build.
    pub fn offers(&self, id: &str) -> bool {
        !(self.release && OUT_OF_V1.contains(&id))
    }

    /// Everything shown except the panels whose ids are in `hidden` (ids not in the registry
    /// are ignored).
    pub fn from_hidden<S: AsRef<str>>(hidden: &[S]) -> PanelSet {
        let mut set = PanelSet::default();
        for h in hidden {
            set.set(h.as_ref().trim(), false);
        }
        set
    }

    /// The ids of the hidden panels, in registry order (what the settings file keeps).
    pub fn hidden_ids(&self) -> Vec<String> {
        REGISTRY.iter().zip(&self.shown).filter(|(_, s)| !**s).map(|(p, _)| p.id.to_string()).collect()
    }

    /// Whether the panel is shown (false for an id that is not registered, or not offered by this build).
    pub fn is_shown(&self, id: &str) -> bool {
        REGISTRY.iter().position(|p| p.id == id).is_some_and(|i| self.shown[i] && self.offers(id))
    }

    /// Show or hide a panel. Returns false for an id that is not registered, and for hiding the
    /// Editor (it can't be closed).
    pub fn set(&mut self, id: &str, shown: bool) -> bool {
        if (!shown && !is_closable(id)) || (shown && !self.offers(id)) {
            return false;
        }
        match REGISTRY.iter().position(|p| p.id == id) {
            Some(i) => {
                self.shown[i] = shown;
                true
            }
            None => false,
        }
    }

    /// Flip a panel. Returns its new state, or `None` for an id that is not registered.
    pub fn toggle(&mut self, id: &str) -> Option<bool> {
        let now = !self.is_shown(id);
        self.set(id, now).then_some(now)
    }

    /// Carry out a control action name: `window.toggle.<id>`, `window.show.<id>` or
    /// `window.hide.<id>`. `None` when the name is not a window action; `Some(Err)` when it is
    /// but names no panel; `Some(Ok(shown))` with the panel's state afterwards.
    pub fn apply_action(&mut self, name: &str) -> Option<Result<bool, String>> {
        let rest = name.strip_prefix("window.")?;
        let (verb, id) = rest.split_once('.')?;
        if !matches!(verb, "toggle" | "show" | "hide") {
            return None;
        }
        if verb != "show" && !is_closable(id) && by_id(id).is_some() {
            return Some(Err("the Editor is always shown and can't be closed".into()));
        }
        let result = match verb {
            "toggle" => self.toggle(id),
            "show" => self.set(id, true).then_some(true),
            _ => self.set(id, false).then_some(false),
        };
        Some(result.ok_or_else(|| format!("no panel with the id {id:?}")))
    }

    /// `waveform=1 spectral=1 history=0`: the control channel's report.
    pub fn report(&self) -> String {
        REGISTRY.iter().map(|p| format!("{}={}", p.id, u8::from(self.is_shown(p.id)))).collect::<Vec<_>>().join(" ")
    }
}
