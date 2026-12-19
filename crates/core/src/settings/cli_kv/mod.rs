//! Key/value preference `get` and `set`, primitive parsers, and native-path hex codecs.

mod get;
mod parse;
mod path_hex;
mod set;

pub use parse::marker_name;
pub(super) use parse::{parse_bool, parse_flag, parse_view, unknown_key};
pub(super) use path_hex::{hex_encode, needs_hex, path_to_native};
