//! The Markers panel (A172-A175, A181): a table of the markers and ranges. A click picks a row,
//! a double-click goes to it (makes it the time selection), a click on the name of the only
//! picked row renames it; plus the state for dragging a marker's handle in the ruler.
//!
//! Kept out of `app.rs` so that file only gains the few lines that call it.

mod state;
#[cfg(test)]
mod tests;
mod time_edit;
mod ui;

pub use state::MarkersUi;
pub use time_edit::{Edge, commit_typed_extent};
