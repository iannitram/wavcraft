//! The order of the open documents. The current document's state lives in the window's own
//! fields; every other document is parked here, and switching swaps the two. This type only
//! keeps the order and the index, so it can be tested without a window.

mod ops;
mod types;
#[cfg(test)]
mod unit_tests;

pub use types::{DocList, Where};
