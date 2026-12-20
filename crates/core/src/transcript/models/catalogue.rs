//! Pinned speech model catalogue and local model folder helpers.

use std::path::{Path, PathBuf};

#[cfg(feature = "whisper")]
use super::DownloadEntry;

/// A file published as part of a speech model repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelFile {
    /// The file name inside the repository.
    pub name: &'static str,
    /// The expected SHA-256, as 64 lower-case hexadecimal digits.
    pub sha256: &'static str,
}

/// A pinned speech model repository and its files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    pub id: &'static str,
    pub repo: &'static str,
    pub revision: &'static str,
    pub files: &'static [ModelFile],
}

/// OpenAI Whisper base, pinned to the published repository revision.
///
/// Includes `generation_config.json` because `craft-asr`'s `Whisper::load` requires and
/// verifies all four files (`config.json`, `generation_config.json`, `tokenizer.json`,
/// `model.safetensors`) for alignment heads and suppressed tokens.
pub const WHISPER_BASE: Model = Model {
    id: "whisper-base",
    repo: "openai/whisper-base",
    revision: "e37978b90ca9030d5170a5c07aadb050351a65bb",
    files: &[
        ModelFile { name: "config.json", sha256: "a153c53883a6799b6f056b4a8d1a515c9926d03994682ba88a7616618d7da0c1" },
        ModelFile { name: "generation_config.json", sha256: "444b3f636d2fff89dd9ecf549e2a085b61f7ff0fa0246d4628bac6a3b8cc9ba4" },
        ModelFile { name: "tokenizer.json", sha256: "27fc476bfe7f17299480be2273fc0608e4d5a99aba2ab5dec5374b4482d1a566" },
        ModelFile { name: "model.safetensors", sha256: "07cadb9f25677c8d50df603e66a98fbd842cce45047139baeb16e6219a1e807b" },
    ],
};

/// The default root folder for downloaded speech models: `<local app data dir>/wavcraft/models`.
pub fn default_models_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("wavcraft").join("models")
}

/// The folder where `model`'s files live inside `models_dir`.
pub fn model_dir(models_dir: &Path, model: &Model) -> PathBuf {
    models_dir.join(model.id)
}

/// Names of the files in `model` that are not present as regular files in `folder`.
pub fn missing_files(folder: &Path, model: &Model) -> Vec<&'static str> {
    model.files.iter().map(|f| f.name).filter(|name| !folder.join(name).is_file()).collect()
}

impl Model {
    /// The URL of `file` at this model's pinned revision.
    pub fn url(&self, file: &ModelFile) -> String {
        format!("https://huggingface.co/{}/resolve/{}/{}", self.repo, self.revision, file.name)
    }

    /// A downloadable file from this model.
    #[cfg(feature = "whisper")]
    pub fn entry(&self, file: &ModelFile) -> DownloadEntry {
        DownloadEntry { name: file.name, url: self.url(file), sha256: file.sha256 }
    }
}
