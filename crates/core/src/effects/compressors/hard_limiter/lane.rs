use std::collections::VecDeque;

pub(super) struct Lane {
    t: u64,
    window: VecDeque<(u64, f64)>,
    held: f64,
    boxed: VecDeque<f64>,
    sum: f64,
}

impl Lane {
    /// Preallocate monotonic-minimum and boxcar-smoothing deques for a `look`-frame lookahead window.
    pub(super) fn with_capacity(look: usize) -> Lane {
        Lane { t: 0, window: VecDeque::with_capacity(look + 2), held: 1.0, boxed: VecDeque::with_capacity(look + 2), sum: 0.0 }
    }

    /// Push the gain needed now; returns the gain for the frame `look` frames ago.
    pub(super) fn step(&mut self, need: f64, look: usize, rel: f64) -> f64 {
        let t = self.t;
        self.t += 1;
        // Monotonic deque maintains the minimum required gain across the next `look` frames in O(1) amortized time.
        while self.window.back().is_some_and(|(_, v)| *v >= need) {
            self.window.pop_back();
        }
        self.window.push_back((t, need));
        while self.window.front().is_some_and(|(i, _)| *i + (look as u64) < t) {
            self.window.pop_front();
        }
        let m = self.window.front().map_or(1.0, |(_, v)| *v);
        // Release towards unity, never above what the window needs.
        self.held = (self.held + rel * (1.0 - self.held)).min(m);
        self.boxed.push_back(self.held);
        self.sum += self.held;
        if self.boxed.len() > look {
            self.sum -= self.boxed.pop_front().unwrap_or(1.0);
        }
        // Boxcar moving average over `look` frames eases gain transitions linearly into upcoming peaks.
        (self.sum / self.boxed.len().max(1) as f64).clamp(0.0, 1.0)
    }

    /// Reset lane timestamps, monotonic-minimum window, and boxcar smoothing state.
    pub(super) fn clear(&mut self) {
        self.t = 0;
        self.window.clear();
        self.held = 1.0;
        self.boxed.clear();
        self.sum = 0.0;
    }
}
