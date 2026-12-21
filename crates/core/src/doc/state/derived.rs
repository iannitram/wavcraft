//! Sample-rate position rescaling, metadata updates, and origin offset queries on [`DocState`].

use std::sync::Arc;

use soundcraft_audio_io::BwfInfo;

use crate::meta::Metadata;

use super::{DocState, rescale_frame};

impl DocState {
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

    /// Replaces the test-only frame-position stand-in vector.
    #[cfg(test)]
    pub(crate) fn set_standin(&mut self, positions: Vec<u64>) {
        self.standin = positions;
    }

    /// Returns the test-only frame-position stand-in slice.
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
