//! The Convert Sample Type and Interpret Sample Rate dialogs (Edit menu, Shift+T). They only
//! collect settings; the window runs `wavcraft_core::convert` on a worker thread.

mod dialog;
mod interpret;
mod state;

#[cfg(test)]
mod tests;

pub use interpret::interpret_dialog;
pub use state::{ConvertDialog, Outcome};
