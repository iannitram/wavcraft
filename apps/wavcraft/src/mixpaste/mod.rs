//! Edit › Mix Paste in the window (f22): the control line, the dialog's settings and the
//! source file. The editing itself is `wavcraft_core::doc::edit::mix_paste`.

mod dialog;
mod parse;
#[cfg(test)]
mod unit_tests;

pub use dialog::Dialog;
pub use parse::{Request, clip_from_file, parse};
