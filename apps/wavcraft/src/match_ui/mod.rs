//! The Match Loudness panel (f33; `match` in `panels::REGISTRY`): the open document in a list, Scan (measure), the target
//! settings, and Run (one undoable step). The work is `wavcraft_core::match_loudness`, on a worker
//! thread so the window stays responsive; the app pushes the finished edit on the history.

mod model;
#[cfg(test)]
mod tests;
mod ui;
mod worker;

pub use model::{Finished, MatchUi, ResultRow, result_rows};
