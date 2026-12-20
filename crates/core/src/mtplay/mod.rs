//! Playing a multitrack session (f114, roadmap C074): offline rendering, the playback snapshot, and
//! a silent transport for headless runs. The mix engine (`soundcraft-mix`, the same code the
//! device callback runs) does all the rendering; this module owns no mixing of its own.
//!
//! * [`render`]: the main mix over a frame range, planar (the unit tests' reference).
//! * [`PlaybackSession`]: the session as the audio thread plays it. Every source goes behind a
//!   `ReadAheadSource` (a background thread fills a lock-free ring; the audio callback only pops
//!   and copies, and counts an underrun if the data is late), so a source that reads from disk can
//!   never block the callback. Sources are in RAM today (the disk-backed adapter, issue #315, is
//!   not on this branch); the wrapper is the same for both.
//! * [`SilentPlayer`]: a transport with no device (`WAVCRAFT_NO_AUDIO=1`): a thread that renders
//!   the session through the mix engine at real time and throws the samples away, so position,
//!   stop and underrun counts behave as with a device. It never opens any audio device.

mod render;
mod session;
mod silent_player;

#[cfg(test)]
#[path = "mtplay_tests.rs"]
mod tests;

pub use render::render;
pub use session::PlaybackSession;
pub use silent_player::{SILENT_BLOCK, SilentPlayer};
