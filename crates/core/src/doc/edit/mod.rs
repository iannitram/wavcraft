//! Edits (task 04): pure functions from one [`DocState`](super::DocState) to the next.
//!
//! Every edit takes the state it starts from and returns an [`Edit`]: the new state, the label
//! the History panel shows ("Delete", "Delete Audio", …) and the [`Change`] it made (what the
//! views must redraw, task 05). The old state is untouched, and the new one shares every block
//! and every channel the edit did not change, so undo is keeping the old state
//! ([`super::history`]).
//!
//! Rules:
//!
//! - A range is a half-open `Range<u64>` of frames. An empty range is a no-op: the edit returns
//!   the same state, with [`Change::None`], and the history records nothing (Audition greys
//!   Crop, Cut and Delete out with nothing selected).
//! - Channels never differ in length, so an edit that changes the length acts on all channels,
//!   and with only some channels in its mask an edit keeps the length, as the installed Audition
//!   does (26.5.0.82, `plan/tasks/audition-check.md`, 2026-10-16 Result): [`delete`] (and so
//!   [`cut`]) silences the range in those channels (History: "Delete Audio"); [`crop`] silences
//!   everything outside the range in those channels; [`paste`] overwrites in those channels from
//!   its start for the clip's length instead of inserting, and when that would run past the end
//!   of the file the file grows and the other channels are padded with exact silence (#60,
//!   Audition 26.5 checked 2026-10-23).
//! - Samples are copied only where new audio is made: [`replace_range`], a stereo clip mixed into
//!   a mono document, a clip from another document's store, and the crossfades.
//! - **Crossfades** ([`Crossfades`], on by default at 2 ms and 5 ms, as Audition's Preferences >
//!   Data): `cut_join` where Delete or Cut closes a gap, `edge` at every other boundary an edit
//!   makes (both ends of a paste, of a silence, of an inserted silence, of a `replace_range`, of
//!   the silences a one-channel crop makes). A crop of all channels has none. Each crossfade is
//!   one small new block, built from the audio that runs past the boundary on each side; where
//!   there isn't enough (the start or end of the file, a short paste) it shortens to what there
//!   is. Zero turns a crossfade off, and tests for exact content
//!   use [`Crossfades::NONE`].
//! - The crossfade curve is a raised cosine with the two gains summing to 1 (see
//!   [`crossfade_gain`]), not equal-power: equal-power lifts correlated audio by up to 3 dB in
//!   the middle of the fade, which clicks at the edges of an effect (the same audio on both
//!   sides), while this curve never steps by more than the audio itself at any phase once the
//!   fade is longer than half a period.

mod mix_paste;
mod ops;
mod piece_build;
mod types;

pub use mix_paste::{MixMode, MixOptions, mix_paste, mix_paste_frames};
pub use ops::{copy, crop, cut, delete, generate, insert_file, insert_silence, paste, replace_range, silence};
pub use types::{
    CROP, CROP_AUDIO, CUT, CUT_AUDIO, Change, ChannelMask, Clip, Crossfades, DELETE, DELETE_AUDIO, Edit, EditError, INSERT_FILE, INSERT_SILENCE,
    MIX_PASTE, PASTE, PASTE_AUDIO, PasteAt, SILENCE, crossfade_gain,
};
