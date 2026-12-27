//! Filter and phase shifter factory presets (DeHummer, Notch Filter, Scientific Filter, Graphic Phase Shifter).

mod dehummer;
mod graphic_phase_shifter;
mod notch;
mod scientific_filter;

pub(super) use dehummer::dehummer;
pub(super) use graphic_phase_shifter::graphic_phase_shifter;
pub(super) use notch::notch;
pub(super) use scientific_filter::scientific_filter;
