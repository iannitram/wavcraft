//! Whisper model resolution, availability status, and synchronous transcription execution.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use wavcraft_core::DocState;
use wavcraft_core::transcript::Transcript;
#[cfg(feature = "whisper")]
use wavcraft_core::transcript::transcribe;

/// The user-facing status a scan shows when it cannot start. `feature_compiled` says whether the
/// `whisper` feature was built in.
pub fn unavailable_status(feature_compiled: bool) -> &'static str {
    if feature_compiled {
        "Transcription needs its speech model; download the whisper base model to enable it."
    } else {
        "Transcription is not available in this build; rebuild with the whisper feature to enable it."
    }
}

/// Whether starting real transcription requires downloading missing Whisper model files first.
/// Always `false` when `WAVCRAFT_FAKE_SPEECH=1` or when built without the `whisper` feature.
pub fn needs_model_download() -> bool {
    let fake = std::env::var("WAVCRAFT_FAKE_SPEECH").as_deref() == Ok("1");
    #[cfg(feature = "whisper")]
    {
        needs_model_download_in(&model_folder(), fake)
    }
    #[cfg(not(feature = "whisper"))]
    {
        needs_model_download_in(Path::new(""), fake)
    }
}

/// Pure helper for `needs_model_download` against an explicit `folder` and `fake` flag.
pub(crate) fn needs_model_download_in(folder: &Path, fake: bool) -> bool {
    if fake {
        return false;
    }
    #[cfg(feature = "whisper")]
    {
        !wavcraft_core::transcript::models::missing_files(folder, &wavcraft_core::transcript::models::WHISPER_BASE).is_empty()
    }
    #[cfg(not(feature = "whisper"))]
    {
        let _ = folder;
        false
    }
}

/// Resolves the Whisper model directory from `WAVCRAFT_MODELS_DIR` (direct or root layout) or the default models path.
#[cfg(feature = "whisper")]
pub(super) fn model_folder() -> std::path::PathBuf {
    use wavcraft_core::transcript::models::{WHISPER_BASE, default_models_dir, model_dir};
    if let Some(dir) = std::env::var_os("WAVCRAFT_MODELS_DIR").filter(|d| !d.is_empty()) {
        let root = std::path::PathBuf::from(dir);
        if root.join("config.json").is_file() {
            return root;
        }
        return model_dir(&root, &WHISPER_BASE);
    }
    model_dir(&default_models_dir(), &WHISPER_BASE)
}

/// Runs real Whisper transcription using the resolved model folder.
#[cfg(feature = "whisper")]
pub(super) fn run_real(state: &DocState, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> Result<Option<Transcript>, String> {
    run_real_from(&model_folder(), state, cancel, progress)
}

/// Fallback when built without the `whisper` feature; delegates to `run_real_from` to return the unavailable status.
#[cfg(not(feature = "whisper"))]
pub(super) fn run_real(state: &DocState, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> Result<Option<Transcript>, String> {
    run_real_from(Path::new(""), state, cancel, progress)
}

/// Loads `WhisperEngine` from `folder` and transcribes `state`, mapping missing models or disabled builds to `unavailable_status`.
pub(super) fn run_real_from(
    folder: &Path,
    state: &DocState,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64),
) -> Result<Option<Transcript>, String> {
    #[cfg(feature = "whisper")]
    {
        let mut engine = match wavcraft_core::transcript::WhisperEngine::load(folder) {
            Ok(engine) => engine,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(unavailable_status(true).to_string());
            }
            Err(e) => return Err(e.to_string()),
        };
        transcribe(state, &mut engine, cancel, progress).map_err(|e| e.to_string())
    }
    #[cfg(not(feature = "whisper"))]
    {
        let _ = (folder, state, cancel, progress);
        Err(unavailable_status(false).to_string())
    }
}
