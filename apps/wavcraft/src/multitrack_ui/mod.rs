//! The Multitrack editor view (f103): track headers (name, mute, solo, volume) and a timeline
//! that draws each track's clips as plain boxes, over `wavcraft_core::multitrack`. Also the
//! control verbs `SESSION`, `TRACK`, `CLIP`, `CLIPPROP` and `VIEW`, so a script can drive it.

mod automation;
mod clips;
mod control;
mod dialogs;
mod header;
mod lanes;
mod menu;
mod ruler;
mod session;
mod state;
mod transport;

pub use control::tokens;
pub use menu::{MtRequest, OpenFileEntry};
use state::PropsForm;
pub use state::{MtTool, MtView, NewDialog};
pub use transport::Transport;
