use std::sync::Arc;

use soundcraft_audio_io::BwfInfo;

use crate::markers::Markers;
use crate::meta::Metadata;
use crate::store::Store;
use crate::transcript::Transcript;

use super::{Channel, SourceFormat};

/// Why a [`DocState`] could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocError {
    /// Channels of different lengths.
    LengthMismatch(Vec<u64>),
    NoChannels,
    ZeroSampleRate,
}

impl std::fmt::Display for DocError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DocError::LengthMismatch(l) => write!(f, "channels differ in length: {l:?}"),
            DocError::NoChannels => write!(f, "a document needs at least one channel"),
            DocError::ZeroSampleRate => write!(f, "a document needs a sample rate"),
        }
    }
}

impl std::error::Error for DocError {}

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

    /// The hook for per-document state stored as frame positions (markers, regions, loop
    /// points): re-express them for a change of sample rate from `old_rate` to `new_rate` with
    /// [`rescale_frame`]. A row that adds such state adds its line here. Selection and cursor
    /// belong to the window, not the document, and are rescaled by the caller.
    pub fn rescale_positions(&mut self, old_rate: u32, new_rate: u32) {
        if !self.markers.is_empty() {
            let scaled = self.markers.map_positions(|f| rescale_frame(f, old_rate, new_rate));
            self.markers = Arc::new(scaled);
        }
        if let Some(t) = &self.transcript {
            let mut scaled = (**t).clone();
            scaled.sample_rate = new_rate;
            for w in &mut scaled.words {
                w.start = rescale_frame(w.start, old_rate, new_rate);
                w.end = rescale_frame(w.end, old_rate, new_rate);
            }
            // Rounding can make a very short word empty; drop it rather than keep a backwards one.
            scaled.words.retain(|w| w.start < w.end);
            self.transcript = Some(Arc::new(scaled));
        }
        #[cfg(test)]
        for p in &mut self.standin {
            *p = rescale_frame(*p, old_rate, new_rate);
        }
    }

    #[cfg(test)]
    pub(crate) fn set_standin(&mut self, positions: Vec<u64>) {
        self.standin = positions;
    }

    #[cfg(test)]
    pub(crate) fn standin(&self) -> &[u64] {
        &self.standin
    }

    /// This state with `meta` as its metadata: the audio is shared, nothing is copied. `bwf`
    /// follows the `bext` so the views that show it agree.
    pub fn with_metadata(&self, meta: Metadata) -> DocState {
        let mut src = (*self.source).clone();
        src.bwf = meta.bext.as_ref().map(|b| BwfInfo {
            description: b.description.clone(),
            originator: b.originator.clone(),
            originator_reference: b.originator_reference.clone(),
            origination_date: b.origination_date.clone(),
            origination_time: b.origination_time.clone(),
            time_reference: b.time_reference,
        });
        src.meta = meta;
        DocState { source: Arc::new(src), ..self.clone() }
    }

    /// How many frames later than the opened file's first frame this state starts, when its
    /// first piece is audio of the opened file; 0 when the start is new material.
    pub fn start_shift(&self) -> u64 {
        let Some(piece) = self.channels.first().and_then(|c| c.pieces().first()) else { return 0 };
        let id = piece.block().block().id;
        self.source.origin.iter().find(|(b, _)| *b == id).map_or(0, |(_, at)| at + u64::from(piece.offset()))
    }
}
