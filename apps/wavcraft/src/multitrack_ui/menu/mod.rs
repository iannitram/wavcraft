//! The Multitrack Editor's right-click menus, after Audition 2025's (recorded 2026-12-08): the
//! one on an empty stretch of a track lane, and the one on a clip. Each item names Audition's
//! command and shortcut; what WavCraft cannot do yet is shown greyed out, as Audition greys out
//! what does not apply. The menus only say what was chosen ([`MtCmd`]); [`super::MtView::run_cmd`]
//! does it, after the frame's drawing lets go of the session. Also here: the Multitrack undo stack
//! (a full snapshot of the session plus clip types and tempo metadata before each edit), the clip
//! clipboard, Bounce To New Track, and all Multitrack modal / inline dialogs.

mod context;
#[cfg(test)]
mod dialog_cancel_tests;
#[cfg(test)]
mod dialog_enter_tests;
mod dialogs;
mod edit_cmds;
mod session_cmds;
#[cfg(test)]
mod tests;
mod types;
mod undo;

pub use types::{MtRequest, OpenFileEntry};

pub(crate) use context::{clip_menu, lane_menu};
pub(crate) use dialogs::{
    AddTracksForm, ClipColorForm, InlineGainForm, InlineRenameForm, MatchLoudnessForm, SessionPropsForm, SilenceInsertForm, StretchPropsForm,
};
pub(crate) use types::{MenuState, MtCmd, MtMarkerKind, MtSnapshot, facts};
pub(crate) use undo::push_undo;
