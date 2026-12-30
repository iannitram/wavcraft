//! The spectral display's controls on the app: the divider between it and the waveform, the
//! View menu's entry, the resolution keys and the `SPECTRAL …` control verb. The options are the
//! Spectral Displays preferences (`spec_resolution`, `spec_window`, `spec_db_range`) plus the
//! divider's share (`spec_split_pct`); whether the display shows is the Window menu's panel.

mod control;
mod menus;
mod state;
pub(in crate::app) mod widgets;

pub(super) use state::EditToPicture;
pub use widgets::divider;
pub(super) use widgets::{FreqDrag, draw_freq_ruler, set_axis};
