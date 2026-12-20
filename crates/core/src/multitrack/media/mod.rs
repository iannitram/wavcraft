//! Audio file import, channel fitting, resampling, and source audio access for [`Multitrack`](super::Multitrack).

mod convert;
mod import;
mod source;

/// The most samples (frames times channels) one imported clip may hold in RAM: 256 MiB of `f32`.
pub const MAX_IMPORT_SAMPLES: u64 = 64 * 1024 * 1024;
/// The largest file read for an import (it is decoded whole): 256 MiB.
pub const MAX_IMPORT_FILE_BYTES: u64 = 256 * 1024 * 1024;

pub use convert::fit_channels;
pub(crate) use convert::{read_audio_file, resample_model_buffer};
