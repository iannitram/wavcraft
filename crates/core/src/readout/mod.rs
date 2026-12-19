//! What is under the pointer in the editor (A079), and how long an operation took (A327),
//! as plain maths with no window: the app draws the numbers, the tests check them.
//!
//! Pixel positions are relative to the editor's top-left corner, as the app's painter uses them.

mod format;
mod layout;
mod pointer;
#[cfg(test)]
#[path = "readout_tests.rs"]
mod tests;

pub use format::{dbfs, dbfs_text, duration_text, hz_text};
pub use layout::{EditorLayout, Pane};
pub use pointer::Readout;
