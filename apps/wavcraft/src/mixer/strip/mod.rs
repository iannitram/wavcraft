//! Strip state, `MIXER set` command parsing, dB formatting, and session strip helpers.

mod command;
mod db;
mod session;
mod state;

pub use command::{SetCmd, parse_set};
pub use db::{db_text, gain_to_db};
pub(super) use session::any_solo;
pub use session::{audible, fader_pos, master_id, resolve, set, set_fader_pos, track_ids};
pub use state::StripState;
