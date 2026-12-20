//! Bounded, read-only selection preview for an effect dialog (E6).
//!
//! A [`Preview`] renders a selected range through an effect, looping it, for a dialog's live
//! preview: it never writes to the [`Store`], makes no edit and touches no history, so the caller
//! can hear parameter changes on a worker without touching the device callback.

mod engine;
mod render;

pub use engine::Preview;

#[cfg(test)]
mod tests;
