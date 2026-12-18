//! Generators (f21, roadmap A303/A304): Generate › Tones and Generate › Noise. A [`Generator`]
//! describes its settings with the same [`ParamDesc`](crate::effects::ParamDesc) list effects use
//! (so the effect dialog draws it) and makes one [`Source`] per channel;
//! [`crate::actions::Editor::generate`] streams the sources through [`crate::doc::edit::generate`]
//! in chunks, so nothing is generated whole in RAM. [`render`] makes a short buffer for the
//! dialog's Preview.
//!
//! Levels: `amp` is the peak ceiling in dBFS. A tone's components are scaled so their sum never
//! passes it; noise is scaled to a fixed share of full scale and then limited to it, so white
//! noise sits at the ceiling and pink and brown a little below it.
//!
//! To add a generator: implement [`Generator`] and add it to [`REGISTRY`].

mod noise;
mod registry;
mod tones;

#[cfg(test)]
#[path = "tones_noise_tests.rs"]
mod tests;

pub use noise::{COLORS, Noise, XorShift};
pub use registry::{Generator, REGISTRY, Source, all, defaults, find, parse_params, render, validate};
pub use tones::{Tones, WAVES};
