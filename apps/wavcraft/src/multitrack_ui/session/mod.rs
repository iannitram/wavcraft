//! Session lifecycle, file/document insertion, effects rack integration, and source helpers on `MtView`.

mod insert;
mod lifecycle;
mod rack;
mod sources;
mod unsaved;

pub use unsaved::{Replace, SavedMark};
