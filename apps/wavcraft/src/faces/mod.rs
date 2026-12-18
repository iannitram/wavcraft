//! The Podcast face: its steps and the tools each step offers.

mod layout;
mod step;
mod tools;
#[cfg(test)]
mod unit_tests;

use wavcraft_core::settings::Face;

pub use layout::{button_min_size, panels_shown};
pub use step::Step;
pub use tools::{step_of, tool_label, tools};

/// The face switch's choices, in the order the View menu's radios and the toolbar's two-way switch
/// show them: Studio first, then Podcast. The window's set-face function carries the choice out.
pub const FACE_SWITCH: [(Face, &str); 2] = [(Face::Studio, "Studio"), (Face::Podcast, "Podcast")];
