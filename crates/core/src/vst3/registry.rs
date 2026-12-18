use std::sync::Mutex;

use super::types::{Found, PREFIX};

static FOUND: Mutex<Vec<Found>> = Mutex::new(Vec::new());

/// Remember a scan's plugins for [`resolve`] and the slot menus.
pub fn set_found(plugins: Vec<Found>) {
    *FOUND.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = plugins;
}

/// The plugins the last scan found.
pub fn found() -> Vec<Found> {
    FOUND.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// The plugin a slot's effect text means: `vst3:<name>` (case-insensitive) or `vst3:<class id>`.
pub fn resolve(spec: &str) -> Result<Found, String> {
    let key = spec.strip_prefix(PREFIX).unwrap_or(spec).trim();
    let list = found();
    list.iter().find(|f| f.id.eq_ignore_ascii_case(&format!("{PREFIX}{key}")) || f.name.eq_ignore_ascii_case(key)).cloned().ok_or_else(|| {
        if list.is_empty() {
            format!("no VST3 plugin named {key:?}: none found yet (run VST3 scan)")
        } else {
            format!("no VST3 plugin named {key:?} (VST3 list shows what was found)")
        }
    })
}

/// Whether a slot's effect text names a hosted plugin.
pub fn is_vst3(effect: &str) -> bool {
    effect.starts_with(PREFIX)
}
