//! Document state representation, validation errors, and audio/marker state constructors.

use std::sync::Arc;

use crate::markers::Markers;
use crate::store::Store;
use crate::transcript::Transcript;

use super::{Channel, SourceFormat};

mod derived;

/// Why a [`DocState`] could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocError {
    /// Channels of different lengths.
    LengthMismatch(Vec<u64>),
    NoChannels,
    ZeroSampleRate,
}

impl std::fmt::Display for DocError {
    /// Formats the document construction error for display.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DocError::LengthMismatch(l) => write!(f, "channels differ in length: {l:?}"),
            DocError::NoChannels => write!(f, "a document needs at least one channel"),
            DocError::ZeroSampleRate => write!(f, "a document needs a sample rate"),
        }
    }
}

impl std::error::Error for DocError {}

/// Validates that channel count, sample rate, and channel lengths form a consistent document state.
fn check_parts(channels: &[Arc<Channel>], sample_rate: u32) -> Result<(), DocError> {
    if channels.is_empty() {
        return Err(DocError::NoChannels);
    }
    if sample_rate == 0 {
        return Err(DocError::ZeroSampleRate);
    }
    let lens: Vec<u64> = channels.iter().map(|c| c.len()).collect();
    if lens.windows(2).any(|w| w[0] != w[1]) {
        return Err(DocError::LengthMismatch(lens));
    }
    Ok(())
}

/// One state of a document: its channels (all the same length), sample rate and source.
#[derive(Debug, Clone)]
pub struct DocState {
    pub(super) store: Store,
    pub(super) channels: Vec<Arc<Channel>>,
    pub(super) sample_rate: u32,
    pub(super) source: Arc<SourceFormat>,
    markers: Arc<Markers>,
    /// The word-timed transcript (L1), when the document has been transcribed.
    transcript: Option<Arc<Transcript>>,
    /// Stand-in for the per-document state other rows add (markers on A170): positions in
    /// frames. Tests only; it proves [`DocState::with_parts`] carries state through and
    /// [`DocState::rescale_positions`] moves it.
    #[cfg(test)]
    standin: Vec<u64>,
}

/// `frame` re-expressed at `new_rate` so it keeps its place in time: `frame * new / old`,
/// rounded to the nearest frame (the rule [`crate::convert::convert`] uses for the length).
pub fn rescale_frame(frame: u64, old_rate: u32, new_rate: u32) -> u64 {
    let old = u128::from(old_rate.max(1));
    ((u128::from(frame) * u128::from(new_rate) + old / 2) / old) as u64
}

impl DocState {
    /// Creates a new document state from owned channels and source format metadata.
    pub fn new(store: Store, channels: Vec<Channel>, sample_rate: u32, source: SourceFormat) -> Result<DocState, DocError> {
        DocState::from_shared(store, channels.into_iter().map(Arc::new).collect(), sample_rate, Arc::new(source))
    }

    /// From channels that may be shared with other states (edits keep the ones they don't change).
    pub fn from_shared(store: Store, channels: Vec<Arc<Channel>>, sample_rate: u32, source: Arc<SourceFormat>) -> Result<DocState, DocError> {
        check_parts(&channels, sample_rate)?;
        let doc = DocState {
            store,
            channels,
            sample_rate,
            source,
            markers: Arc::default(),
            transcript: None,
            #[cfg(test)]
            standin: Vec::new(),
        };
        debug_assert!(doc.channels.iter().all(|c| c.len() == doc.len_frames()), "all channels of a DocState are the same length");
        Ok(doc)
    }

    /// The markers of this state (A170); undo and redo restore them with the audio.
    pub fn markers(&self) -> &Arc<Markers> {
        &self.markers
    }

    /// This state with other markers (the audio is shared, not copied).
    pub fn with_markers(&self, markers: Arc<Markers>) -> DocState {
        DocState { markers, ..self.clone() }
    }

    /// The transcript of this state (L1), if any; undo and redo restore it with the audio.
    pub fn transcript(&self) -> Option<&Arc<Transcript>> {
        self.transcript.as_ref()
    }

    /// This state with another transcript, or none (the audio is shared, not copied).
    pub fn with_transcript(&self, transcript: Option<Arc<Transcript>>) -> DocState {
        DocState { transcript, ..self.clone() }
    }

    /// This state with other audio parts and **every other field carried over** (markers and
    /// whatever later rows add). Use this, not [`DocState::from_shared`], to derive a state that
    /// is the same document with changed audio, so nothing per-document is dropped; positions
    /// in frames are not moved here (see [`DocState::rescale_positions`]).
    pub fn with_parts(&self, channels: Vec<Arc<Channel>>, sample_rate: u32, source: Arc<SourceFormat>) -> Result<DocState, DocError> {
        check_parts(&channels, sample_rate)?;
        Ok(DocState { channels, sample_rate, source, ..self.clone() })
    }
}
