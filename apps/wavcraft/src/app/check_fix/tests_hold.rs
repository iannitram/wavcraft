//! Test hook: a gate the next `CHECK fix` job waits at before it starts its work, so a test can
//! cancel the job (or look at the app) while it has certainly not begun. Per thread, so tests do
//! not see each other's.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    static GATE: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// Hold the next fix job until the returned flag is set to true.
pub(crate) fn set() -> Arc<AtomicBool> {
    let gate = Arc::new(AtomicBool::new(false));
    GATE.with(|g| *g.borrow_mut() = Some(gate.clone()));
    gate
}

pub(super) fn take() -> Option<Arc<AtomicBool>> {
    GATE.with(|g| g.borrow_mut().take())
}

pub(super) fn wait(gate: Option<&Arc<AtomicBool>>) {
    if let Some(gate) = gate {
        while !gate.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}
