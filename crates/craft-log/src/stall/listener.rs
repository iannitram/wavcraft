use std::sync::OnceLock;
use std::time::{Duration, Instant};

use super::Watch;

/// How often the watch thread looks.
const TICK: Duration = Duration::from_millis(500);

/// The watch registered with craft-stage, logging with the app's name as the target (so the
/// app's default filter lets it through).
struct Listener {
    target: &'static str,
    watch: Watch,
}

impl craft_stage::Hook for Listener {
    fn enter(&self, id: u64, name: &'static str) {
        let thread = std::thread::current();
        self.watch.enter_at(id, name, thread.name().unwrap_or("?"), Instant::now());
    }

    fn stage(&self, id: u64, stage: &'static str, numbers: &[(&'static str, f64)]) {
        self.watch.stage_at(id, stage, numbers, Instant::now());
    }

    fn leave(&self, id: u64) {
        if let Some((level, text)) = self.watch.leave_at(id, Instant::now()) {
            log::log!(target: self.target, level, "{text}");
        }
    }
}

static LISTENER: OnceLock<Listener> = OnceLock::new();

/// Register the stall watch with craft-stage and start its thread (once per process).
pub fn start(target: &'static str) {
    let listener = LISTENER.get_or_init(|| Listener { target, watch: Watch::default() });
    if !craft_stage::set_hook(listener) {
        return;
    }
    let spawned = std::thread::Builder::new().name("craft-stall".into()).spawn(move || {
        loop {
            std::thread::sleep(TICK);
            for line in listener.watch.check_at(Instant::now(), crate::log_path().as_deref()) {
                log::warn!(target: listener.target, "{line}");
            }
        }
    });
    if let Err(e) = spawned {
        log::warn!(target: target, "stage: no stall watch ({e})");
    }
}
