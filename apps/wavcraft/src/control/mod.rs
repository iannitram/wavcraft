//! A small control channel for scripted checks (the golden task): loopback only, one line per
//! request, one line per answer, no dependencies. Off unless `WAVCRAFT_CONTROL_PORT` is set.
//!
//! Authentication uses a token file validated by `token`; the loopback listener lives in `server`.
//! See `protocol_editor` and `protocol_session` for the full command reference.

mod protocol_editor;
mod protocol_session;
mod server;
mod token;

#[cfg(test)]
mod tests;

pub use server::{Request, start_from_env};
