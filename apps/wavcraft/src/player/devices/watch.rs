//! Background polling for changes to the system's default output device.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};
use std::time::Duration;

use cpal::traits::HostTrait;

use super::super::state::Shared;
use super::enumeration::device_name;

/// The name of the system's default output device, if there is one.
fn default_device_name() -> Option<String> {
    cpal::default_host().default_output_device().and_then(|d| device_name(&d))
}

/// Look at the system's default output device once a second and flag a change to the player (which
/// reopens the output when it follows the default). Ends when the player is dropped.
pub(in super::super) fn watch_default_device(shared: &Arc<Shared>) {
    let weak: Weak<Shared> = Arc::downgrade(shared);
    let spawned = std::thread::Builder::new().name("wavcraft-device-watch".to_string()).spawn(move || {
        let mut last = default_device_name();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let Some(shared) = weak.upgrade() else { break };
            let now = default_device_name();
            if now != last {
                last = now;
                if shared.follow_default.load(Ordering::Relaxed) {
                    shared.device_changed.store(true, Ordering::Release);
                }
            }
        }
    });
    if let Err(e) = spawned {
        log::warn!(target: "wavcraft", "could not start the default-device watcher: {e}");
    }
}
