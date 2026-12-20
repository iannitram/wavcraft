//! Edit range validation and `DocState` / `Edit` finalization.

use std::ops::Range;
use std::sync::Arc;

use crate::doc::{Channel, DocState};
use crate::markers::Shift;

use super::super::types::{Change, Edit, EditError};

pub(in crate::doc::edit) fn check_range(doc: &DocState, range: &Range<u64>) -> Result<(), EditError> {
    let len = doc.len_frames();
    if range.start > range.end || range.end > len {
        return Err(EditError::OutOfRange { range: range.clone(), len });
    }
    Ok(())
}

pub(in crate::doc::edit) fn finish(
    doc: &DocState,
    channels: Vec<Arc<Channel>>,
    label: &str,
    change: Change,
    shift: Shift,
) -> Result<Edit, EditError> {
    let mut state = DocState::from_shared(doc.store().clone(), channels, doc.sample_rate(), doc.source().clone())?;
    // Markers follow the audio (A182); the clamp is a safety net for a shift that left one past the end.
    let base = doc.markers().moved_by(&shift).map_or_else(|| doc.markers().clone(), Arc::new);
    let markers = base.clamped(state.len_frames()).map_or(base, Arc::new);
    state = state.with_markers(markers);
    // The transcript's words move with the audio by `Transcript::moved_by` (L3.3a), the same
    // rules as the markers; a same-length edit keeps them, and undo brings them back with the
    // audio.
    if matches!(shift, Shift::None) {
        if state.len_frames() == doc.len_frames() {
            state = state.with_transcript(doc.transcript().cloned());
        }
    } else {
        state = state.with_transcript(doc.transcript().map(|t| Arc::new(t.moved_by(&shift))));
    }
    let shifts = match shift {
        Shift::None => Vec::new(),
        single => vec![single],
    };
    Ok(Edit { state, label: label.to_string(), change, shifts })
}
