//! Clip edits of the Multitrack Editor, after Audition's Move tool and its right-click menus:
//! moving a clip in time and to another track, Ripple Delete, Paste, Duplicate Selected Track,
//! Delete Empty Tracks, Split All Clips under Playhead, and clip groups.
//!
//! Times are timeline samples. A clip keeps its id when it moves; the clips a paste or a
//! duplicate makes get new ids. A clip that is Locked in Time keeps its start (it can still change
//! track, as in Audition).

mod audio;
mod edit;
mod groups;
mod render_prep;
#[cfg(test)]
mod tests;

pub use edit::ClipboardClips;
pub use render_prep::{clip_loop_len_in, clip_z_in, needs_render_prep, prepare_render_session};
