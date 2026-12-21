//! Real Whisper speech-to-text engine adapter backed by `craft-asr`.

use std::io;
use std::path::Path;

use super::{SpeechEngine, Word};

/// Real Whisper speech-to-text engine backed by `craft-asr` on `candle` (CPU).
pub struct WhisperEngine {
    inner: craft_asr::transcribe::whisper::Whisper,
}

impl WhisperEngine {
    /// Load the Whisper base model from `model_dir`, verifying every file against the pinned
    /// catalogue before parsing. Returns `NotFound` when any model file is missing and
    /// `InvalidData` when files exist on disk but fail size or SHA-256 verification.
    pub fn load(model_dir: &Path) -> io::Result<Self> {
        use craft_asr::transcribe::SpeechError;
        let missing = super::super::models::missing_files(model_dir, &super::super::models::WHISPER_BASE);
        if !missing.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("missing whisper model files in {}: {}", model_dir.display(), missing.join(", ")),
            ));
        }
        let inner = craft_asr::transcribe::whisper::Whisper::load(model_dir, super::super::models::WHISPER_BASE.id).map_err(|err| match err {
            SpeechError::NotInstalled(id) => {
                io::Error::new(io::ErrorKind::InvalidData, format!("whisper model `{id}` files in {} failed verification", model_dir.display()))
            }
            other => io::Error::other(other.to_string()),
        })?;
        Ok(Self { inner })
    }
}

impl SpeechEngine for WhisperEngine {
    /// Transcribe one 16 kHz mono window with Whisper and map words to sample offsets.
    fn window(&mut self, _index: usize, samples: &[f32]) -> io::Result<Vec<Word>> {
        use craft_asr::transcribe::{Options, Transcriber};
        let opts = Options { language: None, diarize: false, max_speakers: 0 };
        let transcript = self.inner.transcribe(samples, &opts, &mut |_, _| true).map_err(|e| io::Error::other(e.to_string()))?;
        Ok(map_asr_words(&transcript.words))
    }
}

/// Convert `craft_asr` words (in media ticks relative to the window start) into
/// [`SpeechEngine::window`] words (trimmed text, 16 kHz sample offsets).
pub fn map_asr_words(words: &[craft_asr::transcribe::Word]) -> Vec<Word> {
    words
        .iter()
        .filter_map(|w| {
            let text = w.text.trim();
            if text.is_empty() {
                return None;
            }
            let start = tick_to_16k_sample(w.start.0);
            let end = tick_to_16k_sample(w.end.0);
            if end <= start {
                return None;
            }
            Some(Word { text: text.to_string(), start, end })
        })
        .collect()
}

/// Convert a media tick offset into a rounded 16 kHz sample offset.
fn tick_to_16k_sample(tick: i64) -> u64 {
    if tick <= 0 {
        return 0;
    }
    let per_sample = u128::from(craft_asr::transcribe::TICKS_PER_SAMPLE as u64);
    let rounded = (u128::from(tick as u64) + per_sample / 2) / per_sample;
    u64::try_from(rounded).unwrap_or(u64::MAX)
}
