//! How the Metadata panel looks at the metadata (roadmap A269, A270, A271): a text filter over
//! the properties, named display sets (which fields the panel shows, saved to a small text file),
//! and the AIFF `AUTH` chunk <-> Dublin Core creator mapping.
//!
//! None of this changes the file's metadata; it only chooses what is listed.

mod aiff_auth;
mod display_sets;
mod rows;
#[cfg(test)]
mod tests;

pub use aiff_auth::{auth_chunk, auth_for, creator_from_auth, creator_from_auth_into};
pub use display_sets::DisplaySets;
pub use rows::{Row, filter_rows, rows};
