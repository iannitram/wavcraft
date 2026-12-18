use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use soundcraft_dsp::Plugin;
use soundcraft_vst3_host as host;

/// What a rack stream needs of a loaded plugin: process a block, and flush its tail. A trait so a
/// test can stand in a mock; the real one is [`host::Vst3Plugin`].
pub(super) trait Hosted: Send {
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize);
    /// The full flush (`setProcessing`/`setActive` off and on). **Not realtime-safe.**
    fn reactivate(&mut self) -> Result<(), String>;
}

impl Hosted for host::Vst3Plugin {
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        Plugin::process(self, io, frames);
    }

    fn reactivate(&mut self) -> Result<(), String> {
        host::Vst3Plugin::reactivate(self).map_err(|e| e.to_string())
    }
}

/// How often the flush thread looks for a request. The audio thread never signals it (no wake-up
/// call, no lock): it only sets a flag, and this thread notices within one period.
pub(super) const FLUSH_POLL: Duration = Duration::from_millis(10);

/// The state a `Vst3Stream` shares with its flush thread.
pub(super) struct Link {
    pub(super) plugin: Mutex<Box<dyn Hosted>>,
    /// A flush was asked for (set by the audio thread) and has not finished (cleared by the flush
    /// thread). The audio side bypasses the plugin while it is set.
    pub(super) flush: AtomicBool,
    /// The last flush failed: the plugin stays bypassed until a later flush succeeds.
    pub(super) broken: AtomicBool,
    /// The plugin has processed audio since it was prepared or last flushed, so it may hold a
    /// tail. A reset of a plugin that is not dirty has nothing to clear and asks for no flush.
    pub(super) dirty: AtomicBool,
    /// The stream is gone: the flush thread ends.
    pub(super) stop: AtomicBool,
}

static FLUSH_ERRORS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn report_flush_error(message: String) {
    let mut list = FLUSH_ERRORS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if list.len() < 16 {
        list.push(message);
    }
}

/// The reasons plugin flushes failed since the last call (a seek or restart could not clear a
/// plugin's tail, so that plugin is bypassed). The app shows them in its error line.
pub fn take_flush_errors() -> Vec<String> {
    std::mem::take(&mut *FLUSH_ERRORS.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

/// The flush thread: wait for a request, run `reactivate` (off the audio thread, holding the
/// plugin's lock so the audio side cannot process meanwhile), then lift the bypass.
pub(super) fn flush_loop(link: &Link, name: &str, poll: Duration) {
    while !link.stop.load(Ordering::Acquire) {
        if !link.flush.load(Ordering::Acquire) {
            std::thread::sleep(poll);
            continue;
        }
        let result = {
            let mut plugin = link.plugin.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| plugin.reactivate())).unwrap_or_else(|_| Err("the plugin panicked".to_string()))
        };
        match result {
            Ok(()) => link.broken.store(false, Ordering::Release),
            Err(e) => {
                link.broken.store(true, Ordering::Release);
                report_flush_error(format!("{name}: could not clear the plugin after a seek ({e}); it is bypassed until the next try"));
            }
        }
        link.flush.store(false, Ordering::Release);
    }
}
