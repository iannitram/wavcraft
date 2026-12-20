//! What one mouse-wheel notch does, by where the pointer is and which modifier keys are held,
//! after Audition's Editor panel (its published behaviour, and the zoom steps measured in
//! Audition 2025 on Windows, 2026-12-07).
//!
//! Waveform Editor:
//!
//! | Pointer over                 | Wheel             | Shift+wheel  | Ctrl+wheel   | Alt+wheel          |
//! |------------------------------|-------------------|--------------|--------------|--------------------|
//! | waveform or spectral display | zoom time         | scroll time  | zoom time    | zoom that display vertically |
//! | time ruler, zoom navigator   | zoom time         | scroll time  | zoom time    | zoom time          |
//! | amplitude ruler              | zoom amplitude    | zoom amplitude | zoom amplitude | zoom amplitude |
//! | frequency ruler              | zoom frequency    | more log / linear | zoom frequency | zoom frequency |
//!
//! Multitrack Editor:
//!
//! | Pointer over   | Wheel          | Shift+wheel | Ctrl+wheel                | Alt+wheel          |
//! |----------------|----------------|-------------|---------------------------|--------------------|
//! | track lanes    | scroll tracks  | scroll time | zoom time                 | zoom track heights |
//! | track headers  | zoom track heights | scroll time | zoom time             | zoom track heights |
//! | time ruler, zoom navigator | zoom time | scroll time | zoom time         | zoom time          |
//!
//! Time zoom is around the pointer (the navigator: around the middle of the view); so is the
//! track-height zoom, which makes every track taller or shorter by the same 4/3 a notch (measured
//! over Audition's track headers, 2026-12-08). Wheel up (away from you) zooms in, scrolls up, or
//! makes the scale more logarithmic. Sideways scrolling (a tilt wheel or a trackpad) always
//! scrolls time.

mod action;
mod input;
mod types;
#[cfg(test)]
mod unit_tests;

pub use action::{NOTCH_SHARE, action, notch_zoom};
pub use input::WheelInput;
pub use types::{WheelAction, WheelMods, WheelZone};
