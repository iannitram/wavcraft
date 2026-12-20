//! Machine-specific audio hardware defaults (f97): the audio hardware preferences (host, devices,
//! buffer size, channel maps) are kept per *device setup*, keyed by the set of device names the
//! system offers. Moving between setups (with and without an external interface) restores the
//! settings last used on that setup. A stored device that is not on offer falls back to the
//! system default. Device lists are passed in, so tests never touch real hardware.

mod hardware;
mod io;
mod store;
#[cfg(test)]
mod tests;

pub use hardware::{Hardware, setup_key, setup_label};
pub use store::{Outcome, Profile, ProfileStore};
