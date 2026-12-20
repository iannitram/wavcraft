//! craft-stage: mark where a long operation is, so a stall can say where it stuck. **Ours, never
//! offered upstream** (part of the self-logging work; see craft-log).
//!
//! ```
//! let job = craft_stage::scope("select.subject");
//! job.stage("load");
//! job.stage_with("grabcut", &[("iteration", 3.0), ("pixels", 1.2e6)]);
//! // … the scope ends when `job` is dropped
//! ```
//!
//! Code that does not hold the scope (a helper deep in a library) marks a stage on the innermost
//! scope open on its own thread:
//!
//! ```
//! let _job = craft_stage::scope("import.prproj");
//! craft_stage::stage("parse"); // a stage of `import.prproj`
//! craft_stage::stage_with("relink", &[("clips", 12.0)]);
//! ```
//!
//! **One scope per parallel item.** With parallel work under one scope, the last stage call wins,
//! so give each item its own scope and the watch names the stuck one. The free [`stage`] follows
//! the thread, not the work: on a worker thread with no scope of its own it marks nothing.
//!
//! No dependencies, and next to free when nothing listens: until a listener is registered with
//! [`set_hook`] (craft-log does that when a program installs its logger), [`scope`] is one atomic
//! load and returns an inert scope, and its calls do nothing. Tests and other embedders pay
//! nothing. No clock is read here, so it builds and runs anywhere the library does.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// Receives scope events. Implemented by craft-log's stall watch.
pub trait Hook: Sync {
    /// A scope named `name` began; `id` is unique in the process.
    fn enter(&self, id: u64, name: &'static str);
    /// Scope `id` moved to stage `stage`; `numbers` are a few (name, value) facts about it.
    fn stage(&self, id: u64, stage: &'static str, numbers: &[(&'static str, f64)]);
    /// Scope `id` ended.
    fn leave(&self, id: u64);
}

static HOOK: OnceLock<&'static dyn Hook> = OnceLock::new();
static NEXT: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// The innermost scope open on this thread (0: none). Only touched while a listener is
    /// registered.
    static CURRENT: Cell<u64> = const { Cell::new(0) };
}

/// Register the listener. Only the first call takes effect; returns whether this one did.
pub fn set_hook(hook: &'static dyn Hook) -> bool {
    HOOK.set(hook).is_ok()
}

/// Whether a listener is registered.
pub fn listening() -> bool {
    HOOK.get().is_some()
}

/// A named piece of work in progress. Ends when dropped (also when unwinding from a panic).
#[must_use = "the scope ends when this value is dropped"]
pub struct Scope {
    id: u64,
    /// The scope that was current on the creating thread before this one.
    prev: u64,
    hook: Option<&'static dyn Hook>,
}

/// Begin a scope named `name` (a command or job name: `import.prproj`, `export`, `select.subject`).
pub fn scope(name: &'static str) -> Scope {
    let Some(hook) = HOOK.get().copied() else { return Scope { id: 0, prev: 0, hook: None } };
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let prev = CURRENT.try_with(|c| c.replace(id)).unwrap_or(0);
    hook.enter(id, name);
    Scope { id, prev, hook: Some(hook) }
}

/// The innermost scope open on this thread moves on to stage `name`; nothing when this thread has
/// no scope open. Without a listener this is one atomic load.
pub fn stage(name: &'static str) {
    stage_with(name, &[]);
}

/// [`stage`], with a few numbers that say how far or how big.
pub fn stage_with(name: &'static str, numbers: &[(&'static str, f64)]) {
    // the hook first: without a listener, thread-local state is never touched
    let Some(hook) = HOOK.get().copied() else { return };
    let id = CURRENT.try_with(Cell::get).unwrap_or(0);
    if id != 0 {
        hook.stage(id, name, numbers);
    }
}

impl Scope {
    /// The scope moves on to stage `name`.
    pub fn stage(&self, name: &'static str) {
        self.stage_with(name, &[]);
    }

    /// The scope moves on to stage `name`, with a few numbers that say how far or how big.
    pub fn stage_with(&self, name: &'static str, numbers: &[(&'static str, f64)]) {
        if let Some(h) = self.hook {
            h.stage(self.id, name, numbers);
        }
    }

    /// Whether anything is listening to this scope.
    pub fn is_active(&self) -> bool {
        self.hook.is_some()
    }
}

impl Drop for Scope {
    /// Restores the creating thread's previous scope if still current, then notifies the listener.
    fn drop(&mut self) {
        if let Some(h) = self.hook {
            // Restore the creating thread's previous scope, but only where this one is still the
            // current one: a scope dropped on another thread, or out of order, leaves that
            // thread's current scope alone. (The creating thread then keeps this ended id as its
            // current one; stages marked against it are ignored by the listener, which no longer
            // knows the id, until the thread's next scope replaces it.)
            let _ = CURRENT.try_with(|c| {
                if c.get() == self.id {
                    c.set(self.prev);
                }
            });
            h.leave(self.id);
        }
    }
}

#[cfg(test)]
mod tests;
