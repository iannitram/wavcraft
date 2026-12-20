//! Physical memory probing and default cache budget calculation.

use crate::store::{MAX_CACHE_BYTES, MIN_CACHE_BYTES};

/// This machine's physical memory in bytes, when the system says.
pub fn physical_memory() -> Option<u64> {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    Some(sys.total_memory()).filter(|m| *m > 0)
}

/// The default cache budget: 1/16 of physical memory, at least 256 MB and at most 1 GB
/// (512 MB on an 8 GB machine). 256 MB when the memory size is unknown.
pub fn default_cache_bytes() -> u64 {
    physical_memory().map_or(MIN_CACHE_BYTES, |m| (m / 16).clamp(MIN_CACHE_BYTES, MAX_CACHE_BYTES))
}
