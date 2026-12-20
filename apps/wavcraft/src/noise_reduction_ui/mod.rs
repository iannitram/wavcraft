//! The Noise Reduction dialog's extra section (G2.6): a graph of the noise print and its
//! threshold curve, and a Select Entire File button, drawn under the generic controls.

mod graph;
mod render;
#[cfg(test)]
mod unit_tests;

use wavcraft_core::view::Selection;

pub use render::section;

/// The selection that covers a document of `total_frames`.
pub fn select_entire_file(total_frames: usize) -> Selection {
    Selection::all(total_frames)
}
