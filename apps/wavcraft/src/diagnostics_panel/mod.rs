//! The Diagnostics window (B050): choose DeClipper or DeClicker and its settings, scan for what
//! it would fix (on a worker thread, cancellable), look at the list, then repair chosen rows or
//! all of them. The window only holds state and draws; the app runs the repair so it lands on
//! the history as one undo step named for the tool.

mod parse;
mod scan;
mod state;
#[cfg(test)]
mod tests;
mod ui;

pub use parse::{parse_rows, parse_tool};
pub use state::{Ask, DiagPanel, Scanned};
