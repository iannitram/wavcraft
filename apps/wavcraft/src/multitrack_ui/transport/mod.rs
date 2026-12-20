//! Multitrack playback transport, recording helpers, timecode formatting, and view zoom/transport methods.

mod player;
mod record;
mod timecode;
mod view;

pub use player::Transport;
pub(super) use record::{start_recording, stop_recording, stop_result, t_armed};
pub(super) use timecode::format_mt_time;
