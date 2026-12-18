//! Background transcription worker (L1.11): runs `wavcraft_core::transcript::transcribe` on a
//! worker thread with progress and Cancel, streamed from the document (statspanel.rs pattern).
//! `WAVCRAFT_FAKE_SPEECH=1` selects the fake speech engine.

mod engine;
#[cfg(test)]
mod tests;
mod worker;

pub use engine::needs_model_download;
#[cfg(test)]
pub(crate) use engine::needs_model_download_in;
#[cfg(test)]
pub use engine::unavailable_status;
pub use worker::TranscriptRun;
