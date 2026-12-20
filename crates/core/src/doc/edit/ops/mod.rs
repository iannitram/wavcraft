//! Core document edit operations: clipboard, range edits, silence, and chunked streaming.

mod clipboard;
mod range;
mod silence;
mod stream;

pub use clipboard::{copy, cut, insert_file, paste};
pub use range::{crop, delete};
pub use silence::{insert_silence, silence};
pub use stream::{generate, replace_range};
