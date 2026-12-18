//! File metadata a WAV carries and a save keeps (roadmap A265, A272, A256, A036): the Broadcast
//! Wave `bext` chunk and the `LIST`/`INFO` tags. Both are read on open into
//! [`SourceFormat::meta`](crate::doc::SourceFormat), edited as one undoable step
//! ([`DocState::with_metadata`](crate::doc::DocState::with_metadata)), and written fresh on
//! save. Every other chunk of the source is copied through by the save (see `save.rs`).
//!
//! The `bext` bytes the app has no field for (version, UMID, loudness, reserved) are kept as
//! they were and written back unchanged.

mod bext;
mod ixml;
mod metadata;
pub mod source_link;
mod vorbis;

#[cfg(test)]
mod tests;

pub use bext::{BEXT_FIXED, Bext, InfoTags, MAX_META_BYTES};
pub use ixml::{ixml_names, ixml_with_names, mask_names};
pub use metadata::{FIELDS, Metadata, escape_lines, unescape_lines};
pub use vorbis::vorbis_comment_body;
