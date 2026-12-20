//! Catalogue of speech model files (L1.7, #1536).

mod catalogue;
#[cfg(feature = "whisper")]
mod download;
#[cfg(test)]
mod tests;
mod verify;

pub use catalogue::{Model, ModelFile, WHISPER_BASE, default_models_dir, missing_files, model_dir};
#[cfg(feature = "whisper")]
pub use download::{DownloadEntry, download};
pub use verify::verify;
