//! Core menu command, request, state, and snapshot types for the Multitrack Editor.

mod commands;
mod state;

pub use commands::MtRequest;
pub use state::OpenFileEntry;

pub(crate) use commands::{MixScope, MtCmd, MtMarkerKind, RippleScope};
pub(crate) use state::{ClipFacts, MenuState, MtSnapshot, facts};

pub(in crate::multitrack_ui::menu) use state::soundcraft_range;
