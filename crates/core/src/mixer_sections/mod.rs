//! Show and hide mixer sections (roadmap C166). A mixer strip has four groups of rows: the EQ,
//! the effects, the sends and the I/O (input and output) rows. The user can hide any of them to
//! make the strips shorter. This file is the core of that: which sections are shown, how to flip
//! one, and a short text form to keep the choice in a settings file.
//!
//! The text form lists the shown sections by id, in the fixed order eq, effects, sends, io, joined
//! by commas ("eq,sends"). No shown section is written as "none". Reading the text ignores case,
//! spaces around items and repeated items, and refuses an empty text, an empty item and any id it
//! does not know. Drawing the strips is not here.

mod section;
mod set;
mod text;

#[cfg(test)]
mod tests;

pub use section::MixerSection;
pub use set::MixerSections;
