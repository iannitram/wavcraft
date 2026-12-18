mod channels;
mod edges;
mod range;
#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;

pub use channels::{CHANNEL_STRIP, channels_for_drag, channels_text, mask_after_drag};
pub use edges::{Edge, GRAB_PX};
pub use range::{Selection, select_to_end, select_to_start};
