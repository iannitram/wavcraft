//! What has to be quiet before a take starts, so that nothing the app plays bleeds into the mic.

use super::WaveApp;

#[cfg(test)]
#[path = "record_start_tests.rs"]
mod tests;

impl WaveApp {
    /// Stop both kinds of dialog preview (the live effect one and the generator's loop, which
    /// would otherwise start again on the next frame), then playback.
    pub(super) fn silence_for_take(&mut self) {
        self.stop_effect_preview();
        self.halt_play();
        self.end_preview();
    }
}
