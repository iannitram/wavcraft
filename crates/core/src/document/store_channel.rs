//! Spectrogram `Samples` adapter over a single channel of a [`DocState`].

use std::sync::OnceLock;

use crate::doc::DocState;
use crate::spectrogram::Samples;

/// One channel of a [`DocState`] as [`Samples`] for the spectrogram: reads go through the store's
/// block cache. A read that fails gives silence (and one log line), never a panic; the first
/// error is kept for [`StoreChannel::into_error`].
pub struct StoreChannel<'a> {
    state: &'a DocState,
    ch: usize,
    error: OnceLock<std::io::Error>,
}

impl<'a> StoreChannel<'a> {
    pub fn new(state: &'a DocState, ch: usize) -> StoreChannel<'a> {
        StoreChannel { state, ch, error: OnceLock::new() }
    }

    /// The first read error, if any read failed (those reads gave silence).
    pub fn into_error(self) -> Option<std::io::Error> {
        self.error.into_inner()
    }
}

impl Samples for StoreChannel<'_> {
    fn len(&self) -> usize {
        usize::try_from(self.state.len_frames()).unwrap_or(usize::MAX)
    }

    fn read(&self, start: usize, out: &mut [f32]) {
        let got = match self.state.read(self.ch, start as u64, out) {
            Ok(n) => n,
            Err(e) => {
                // Only the first error is kept and logged; later ones are dropped unformatted.
                if self.error.set(e).is_ok()
                    && let Some(e) = self.error.get()
                {
                    log::warn!(target: "wavcraft", "reading channel {} from the store failed: {e}", self.ch);
                }
                0
            }
        };
        if let Some(rest) = out.get_mut(got..) {
            rest.fill(0.0);
        }
    }
}
