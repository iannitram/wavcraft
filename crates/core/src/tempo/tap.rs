//! Stateful tap tempo calculator and its default window parameters.

use super::bpm::bpm_from_taps;

pub const TAP_RESET_GAP_MS: f64 = 2000.0;
pub const TAP_WINDOW: usize = 8;

/// Stateful tap tempo calculator.
#[derive(Debug, Clone)]
pub struct TapTempo {
    taps: Vec<f64>,
    window: usize,
    reset_gap_ms: f64,
}

impl TapTempo {
    /// Creates a new TapTempo with default parameters.
    pub fn new() -> Self {
        Self { taps: Vec::new(), window: TAP_WINDOW, reset_gap_ms: TAP_RESET_GAP_MS }
    }

    /// Creates a new TapTempo with custom parameters.
    /// The window is clamped to at least 2 and at most 1024.
    pub fn with_params(window: usize, reset_gap_ms: f64) -> Self {
        const MAX_WINDOW: usize = 1024;
        Self { taps: Vec::new(), window: window.clamp(2, MAX_WINDOW), reset_gap_ms }
    }

    /// Records a tap at the given timestamp.
    /// Returns the current BPM or None if not enough data.
    ///
    /// The new tap is compared against the last retained tap, even if it's a
    /// backward timestamp (which may cause the tap count to decrease).
    pub fn tap(&mut self, now_ms: f64) -> Option<f64> {
        // Ignore non-finite timestamps
        if !now_ms.is_finite() {
            return bpm_from_taps(&self.taps);
        }

        // If we have a previous tap and the gap is larger than reset_gap_ms, clear taps
        if self.taps.last().is_some_and(|last_tap| now_ms - last_tap > self.reset_gap_ms) {
            self.taps.clear();
        }

        // Add the new tap
        self.taps.push(now_ms);

        // Keep only the last window + 1 taps (N = window intervals)
        // Using saturating_add to prevent overflow
        if self.taps.len() > self.window.saturating_add(1) {
            self.taps.remove(0);
        }

        bpm_from_taps(&self.taps)
    }

    /// Resets the tap history.
    pub fn reset(&mut self) {
        self.taps.clear();
    }

    /// Returns the number of taps recorded.
    pub fn tap_count(&self) -> usize {
        self.taps.len()
    }
}

impl Default for TapTempo {
    fn default() -> Self {
        Self::new()
    }
}
