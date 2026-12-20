//! Core edit types: history labels, channel masks, crossfades, outcomes, errors, and clips.

mod channel_mask;
mod clip;
mod crossfade;
mod error;
mod outcome;

#[cfg(test)]
mod tests;

pub use channel_mask::ChannelMask;
pub use clip::Clip;
pub use crossfade::{Crossfades, crossfade_gain};
pub use error::EditError;
pub use outcome::{
    CROP, CROP_AUDIO, CUT, CUT_AUDIO, Change, DELETE, DELETE_AUDIO, Edit, INSERT_FILE, INSERT_SILENCE, MIX_PASTE, PASTE, PASTE_AUDIO, PasteAt,
    SILENCE,
};
