//! WavCraft automation: the control channel's requests, answered either by the window or by
//! a headless engine, so one script works with or without the window.
//!
//! The shape (a `Backend` trait with a `Headless` and a `Remote` implementation) follows
//! SoundCraft's `crates/automation` (MIT OR Apache-2.0, our fork); the code here is written for
//! WavCraft's own request names, which are the ones `apps/wavcraft/src/control/mod.rs` answers:
//!
//! - [`Request`] is one parsed request line (`OPEN`, `SELECT`, `ACTION`, `EFFECT`, `SAVE`, `STATE`),
//!   with [`Request::parse`] and [`Request::line`] as the one spelling both sides use.
//! - [`Backend`] answers a request with the reply text after `OK` (or the reason for `ERR`).
//! - [`headless::Headless`] runs `wavcraft-core` in this process, with no window.
//! - [`remote::Remote`] talks to a running app over the control channel (loopback, token first).
//! - [`mcp::handle`] answers MCP clients (JSON-RPC 2.0, one message per line): `initialize` and
//!   `tools/list` so far.
//! - [`script::parse`] reads a script text into numbered requests.
//!
//! Only the verbs above are here. The window still parses the rest of the channel itself, and
//! its own copy of these (`parse_save_args`, `take_quality`, `take_meta` in `app.rs` are the
//! model for [`SaveArgs::parse`]; N1.6 moves the window onto this parser).

pub mod headless;
pub mod mcp;
pub mod remote;
mod request;
mod save_args;
mod save_tokens;
pub mod script;

pub use request::{Backend, Request};
pub use save_args::SaveArgs;
