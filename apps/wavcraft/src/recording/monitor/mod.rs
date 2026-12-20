//! Software input monitoring for a running take (C025) and its null-sink drain thread.

mod sink;
mod stats;

use std::sync::Arc;

use wavcraft_core::record::MonitorRing;

pub(super) use sink::NullSink;
pub(super) use stats::MonStats;

/// Software input monitoring for the take that is running (C025).
pub(super) struct Mon {
    pub(super) ring: Arc<MonitorRing>,
    pub(super) rate: u32,
    /// False when the output could not take it (`set_monitor_audible`).
    pub(super) audible: bool,
    /// With `WAVCRAFT_MONITOR_SINK=null`, a thread that drains the queue instead of the output
    /// device, so a scripted run hears nothing.
    pub(super) sink: Option<NullSink>,
}
