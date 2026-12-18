//! VST3 plugin hosting in the Effects Rack (f128, alpha), on SoundCraft's `vst3-host` crate.
//!
//! **Scanning never loads a plugin in the app's own process.** [`scan_with`] finds the `.vst3`
//! bundles in the standard folders by looking at the file system only, then asks a worker
//! process (the app itself started with `--vst3-scan <bundle>`) about each bundle, one process
//! per bundle, with a timeout: a plugin that hangs or crashes costs only itself, and is reported
//! in [`ScanReport::skipped`]. The worker prints [`WORKER_TAG`]-tagged lines, so anything a
//! plugin writes to its standard output is ignored.
//!
//! A rack slot holds a plugin as `vst3:<name>` (or `vst3:<class id>`); the name is looked up in
//! the list the last scan found. Loading the chosen plugin into a rack ([`open_stream`]) happens
//! in the app's process (a plugin that crashes there takes the app with it: the host cannot
//! sandbox native code). Plugin parameters and editor windows are not exposed yet.

mod flush;
mod registry;
mod scan;
mod stream;
mod types;

#[cfg(test)]
mod tests;

pub use flush::take_flush_errors;
pub use registry::{found, is_vst3, resolve, set_found};
pub use scan::{default_dirs, find_bundles, parse_worker_output, run_worker, scan_with, worker_lines};
pub use stream::open_stream;
pub use types::{BUNDLE_TIMEOUT, Found, PREFIX, ScanReport, WORKER_FLAG, WORKER_TAG};
