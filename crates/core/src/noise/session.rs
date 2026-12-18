//! Session-wide current [`NoisePrint`] storage.

use std::sync::{Arc, Mutex};

use super::NoisePrint;

static CURRENT: Mutex<Option<Arc<NoisePrint>>> = Mutex::new(None);

/// Make `print` the session's current noise print.
pub fn set_current(print: NoisePrint) {
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(print));
}

/// The session's current noise print, if one was captured.
pub fn current() -> Option<Arc<NoisePrint>> {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Forget the current print.
pub fn clear() {
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = None;
}
