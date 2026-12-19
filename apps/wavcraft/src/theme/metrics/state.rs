#[cfg(not(test))]
use std::sync::atomic::{AtomicBool, Ordering};

use super::{DEFAULT_METRICS, Metrics};

/// The least size of a touch target with Large controls on (M4).
const TOUCH_TARGET: f32 = 44.0;

/// The sizes with Large controls on (`large`) or off: on, every control is at least 44 px high
/// and a handle grabs 22 px either side, a 44 px target.
pub fn metrics_for(large: bool) -> Metrics {
    if large { Metrics { control_height: TOUCH_TARGET, handle_grab: TOUCH_TARGET / 2.0, ..DEFAULT_METRICS } } else { DEFAULT_METRICS }
}

/// Whether Large controls is on. The app sets it from the setting.
#[cfg(not(test))]
static LARGE_SHOWING: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static LARGE_SHOWING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Turn Large controls on or off for everything that reads [`metrics`].
pub fn set_large(large: bool) {
    #[cfg(not(test))]
    LARGE_SHOWING.store(large, Ordering::Relaxed);
    #[cfg(test)]
    LARGE_SHOWING.with(|l| l.set(large));
}

/// The sizes in use now. Panels call this when they lay out or hit-test.
pub fn metrics() -> Metrics {
    #[cfg(not(test))]
    let large = LARGE_SHOWING.load(Ordering::Relaxed);
    #[cfg(test)]
    let large = LARGE_SHOWING.with(std::cell::Cell::get);
    metrics_for(large)
}
