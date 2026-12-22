//! Audio file import, channel fitting, resampling, and source audio access for [`Multitrack`](super::Multitrack).

mod budget;
#[cfg(test)]
mod budget_tests;
mod convert;
mod import;
mod rate;
mod source;

/// The most samples (frames times channels) one imported clip may hold in RAM: 256 MiB of `f32`.
pub const MAX_IMPORT_SAMPLES: u64 = 64 * 1024 * 1024;
/// The largest file read for an import (it is decoded whole): 256 MiB.
pub const MAX_IMPORT_FILE_BYTES: u64 = 256 * 1024 * 1024;

pub use budget::MAX_SESSION_MEDIA_SAMPLES;
pub(crate) use budget::MediaBudget;
pub use convert::fit_channels;
pub(crate) use convert::{read_audio_file, resample_model_buffer};
