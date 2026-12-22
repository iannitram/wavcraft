//! Journal text codec: checksum sealing, wire-format token helpers, encoding, and decoding.

mod checksum;
mod decode;
mod encode;
mod format;
mod state;

pub use checksum::{fnv1a, seal, unseal};
pub(super) use decode::{Parsed, ParsedStep, decode};
pub(super) use encode::encode;
pub(super) use state::apply as apply_state;

/// Version 2 records each step's own sample rate and source, and per-step [`super::Extra`] records.
/// (Version 1 never shipped: it kept one rate and source for all steps.)
const MAGIC: &str = "wavcraft-journal 2";
