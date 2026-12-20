//! Multitrack Effects Rack panel (Track Effects and Clip Effects): keeps Multitrack effects
//! strictly scoped to the selected Multitrack track or clip so applying an effect in Multitrack
//! never touches the Waveform Editor document.
//!
//! - **Track Effects**: edits `track.mixer.inserts[0..10]` directly (processed in real time by
//!   `soundcraft-mix` during playback and mixdown), with a floating live parameter editor window
//!   (including an interactive frequency-response plot for `eq_7band` / `eq_1band`).
//! - **Clip Effects**: builds a WavCraft `RackConfig` and applies it to the selected clip(s)
//!   (automatically converting shared sources to unique copies first, with full Multitrack Undo).

mod clip_fx;
mod insert_editor;
mod state;
mod track_fx;

pub use state::{MtRackAction, MtRackMode, MtRackState, active_insert_summary};
