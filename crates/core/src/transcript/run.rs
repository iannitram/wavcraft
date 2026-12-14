//! The transcription runner (L1.6): the document's pause-aligned 24–30-second windows
//! ([`super::windows::plan`]) through a [`SpeechEngine`], one window at a time, the words mapped
//! back to source frames and the overlap between neighbouring windows deduplicated. Windows wholly
//! inside dead air are skipped, so silence never reaches the model. A worker thread runs it; the
//! cancel flag is read before each window.

use std::io;
use std::ops::Range;
#[cfg(feature = "whisper")]
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use super::mel::{self, SAMPLE_RATE};
use super::windows::{self, plan};
use super::{Transcript, Word};
use crate::diagnostics::silence::{self, SilenceError, SilenceParams};
use crate::doc::DocState;
use crate::doc::edit::{ChannelMask, EditError};

/// A speech-to-text model, fed one window at a time.
pub trait SpeechEngine {
    /// The words of window `index`: `samples` is [`mel::WINDOW_SAMPLES`] samples of 16 kHz mono
    /// ([`mel::log_mel`] turns it into the model's input). Word times are 16 kHz samples from the
    /// window's start. The runner sorts, trims and clips what comes back, so an engine may return
    /// words in any order.
    fn window(&mut self, index: usize, samples: &[f32]) -> io::Result<Vec<Word>>;
}

/// A stand-in engine for tests and the app's fake mode (`WAVCRAFT_FAKE_SPEECH=1`): one word
/// `w<k>` per window `k`, from 1.0 s to 1.5 s into it. It ignores the audio.
#[derive(Debug, Clone, Copy, Default)]
pub struct FakeEngine;

impl SpeechEngine for FakeEngine {
    fn window(&mut self, index: usize, _samples: &[f32]) -> io::Result<Vec<Word>> {
        let rate = u64::from(SAMPLE_RATE);
        Ok(vec![Word { text: format!("w{index}"), start: rate, end: rate * 3 / 2 }])
    }
}

/// Real Whisper speech-to-text engine backed by `craft-asr` on `candle` (CPU).
#[cfg(feature = "whisper")]
pub struct WhisperEngine {
    inner: craft_asr::transcribe::whisper::Whisper,
}

#[cfg(feature = "whisper")]
impl WhisperEngine {
    /// Load the Whisper base model from `model_dir`, verifying every file against the pinned
    /// catalogue before parsing. Returns `NotFound` when any model file is missing and
    /// `InvalidData` when files exist on disk but fail size or SHA-256 verification.
    pub fn load(model_dir: &Path) -> io::Result<Self> {
        use craft_asr::transcribe::SpeechError;
        let missing = super::models::missing_files(model_dir, &super::models::WHISPER_BASE);
        if !missing.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("missing whisper model files in {}: {}", model_dir.display(), missing.join(", ")),
            ));
        }
        let inner = craft_asr::transcribe::whisper::Whisper::load(model_dir, super::models::WHISPER_BASE.id).map_err(|err| match err {
            SpeechError::NotInstalled(id) => {
                io::Error::new(io::ErrorKind::InvalidData, format!("whisper model `{id}` files in {} failed verification", model_dir.display()))
            }
            other => io::Error::other(other.to_string()),
        })?;
        Ok(Self { inner })
    }
}

#[cfg(feature = "whisper")]
impl SpeechEngine for WhisperEngine {
    fn window(&mut self, _index: usize, samples: &[f32]) -> io::Result<Vec<Word>> {
        use craft_asr::transcribe::{Options, Transcriber};
        let opts = Options { language: None, diarize: false, max_speakers: 0 };
        let transcript = self.inner.transcribe(samples, &opts, &mut |_, _| true).map_err(|e| io::Error::other(e.to_string()))?;
        Ok(map_asr_words(&transcript.words))
    }
}

/// Convert `craft_asr` words (in media ticks relative to the window start) into
/// [`SpeechEngine::window`] words (trimmed text, 16 kHz sample offsets).
#[cfg(feature = "whisper")]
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

#[cfg(feature = "whisper")]
fn tick_to_16k_sample(tick: i64) -> u64 {
    if tick <= 0 {
        return 0;
    }
    let per_sample = u128::from(craft_asr::transcribe::TICKS_PER_SAMPLE as u64);
    let rounded = (u128::from(tick as u64) + per_sample / 2) / per_sample;
    u64::try_from(rounded).unwrap_or(u64::MAX)
}

/// Transcribe `doc` with `engine`. `progress` gets 0..=1 (1 at the end); `Ok(None)` when `cancel`
/// was set before a window started. The result is at the document's sample rate and always
/// passes [`Transcript::check`]: words are sorted by start, their text trimmed, empty ones and
/// ones past the end of the document dropped, and a word that starts before the previous one
/// ends starts at that end instead (dropped if nothing is left of it).
pub fn transcribe(
    doc: &DocState,
    engine: &mut dyn SpeechEngine,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64),
) -> io::Result<Option<Transcript>> {
    let rate = doc.sample_rate();
    let len = doc.len_frames();
    let source = mel::windows(doc);
    let total = source.samples();
    progress(0.0);
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let pauses = match silence::scan_silence(doc, 0..len, ChannelMask::ALL, &SilenceParams::default(), cancel) {
        Ok(stretches) => pauses_at_16k(&stretches, rate),
        Err(SilenceError::Edit(EditError::Cancelled)) => return Ok(None),
        Err(e) => return Err(io::Error::other(format!("transcript: cannot find the pauses: {e}"))),
    };
    let planned = plan(&pauses, total);
    let mut words: Vec<Word> = Vec::new();
    for (index, range) in planned.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        // A window is dead air when a pause covers it and runs on past it. A window that is exactly
        // a pause (the whole document is that one stretch) still reaches the engine.
        let dead_air =
            pauses.iter().any(|pause| pause.start <= range.start && range.end <= pause.end && (pause.end - pause.start) > (range.end - range.start));
        if !dead_air {
            let samples = source.range(range.clone())?;
            let mut got = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| engine.window(index, &samples))) {
                Ok(result) => result?,
                Err(_) => return Err(io::Error::other(format!("the speech engine failed on window {index}"))),
            };
            got.sort_by_key(|w| (w.start, w.end));
            let mut fresh: Vec<Word> = Vec::new();
            for w in got {
                let text = w.text.trim();
                if text.is_empty() || w.end <= w.start {
                    continue;
                }
                let start = mel::source_frame(range.start.saturating_add(w.start), rate);
                let end = mel::source_frame(range.start.saturating_add(w.end), rate).min(len);
                if start < end {
                    fresh.push(Word { text: text.to_string(), start, end });
                }
            }
            words = windows::dedupe(&words, &fresh);
        }
        progress((index + 1) as f64 / planned.len() as f64);
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    words.sort_by_key(|w| (w.start, w.end));
    let mut prev_end = 0;
    words.retain_mut(|w| {
        w.start = w.start.max(prev_end);
        if w.start < w.end {
            prev_end = w.end;
            true
        } else {
            false
        }
    });
    progress(1.0);
    Ok(Some(Transcript::new(rate, words)))
}

/// The dead-air stretches in 16 kHz frames, the rate [`super::windows::plan`] counts in. The
/// starts round down and the ends up, so a window kept for its speech still covers the pause.
fn pauses_at_16k(stretches: &[silence::Stretch], rate: u32) -> Vec<Range<u64>> {
    let to_16k = |frame: u64, round_up: bool| -> u64 {
        let num = u128::from(frame) * u128::from(SAMPLE_RATE);
        let den = u128::from(rate.max(1));
        let frames = if round_up { num.div_ceil(den) } else { num / den };
        u64::try_from(frames).unwrap_or(u64::MAX)
    };
    stretches.iter().map(|s| to_16k(s.start, false)..to_16k(s.start.saturating_add(s.len), true)).collect()
}
