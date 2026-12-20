use std::ops::Range;

use super::super::editor::{Editor, Outcome, Repeat};
use crate::doc::edit::{self, EditError};
use crate::effects;
use crate::stft::{Stft, blend_in_band, read_padded};
use crate::view::{LassoSelection, SpectralSelection};

impl Editor {
    /// Runs the effect at index `i` of [`effects::all`] over `spectral`'s time range (whole file when empty),
    /// widened by the band's feather (in ms) and blended through its frequency-time mask as one undo step.
    pub fn run_effect_in_band(&mut self, i: u16, params: Vec<f64>, spectral: &SpectralSelection) -> Result<Outcome, EditError> {
        let len = self.len();
        let mut range = (spectral.time.start() as u64).min(len)..(spectral.time.end() as u64).min(len);
        if range.start >= range.end {
            range = 0..len;
        }
        self.run_effect_masked(i, params, range, spectral.band.feather_ms, |frame, hz| spectral.mask(frame, hz))
    }

    /// Runs the effect at index `i` of [`effects::all`] over `lasso`'s time extent, widened by its feather
    /// (in ms) and blended through its mask as one undo step (C4.7). Empty lasso ranges are no-ops.
    pub fn run_effect_in_lasso(&mut self, i: u16, params: Vec<f64>, lasso: &LassoSelection) -> Result<Outcome, EditError> {
        let len = self.len();
        let Some(extent) = lasso.time_range() else {
            return Ok(Outcome { doc_changed: false, selection: 0..0, message: None });
        };
        let range = (extent.start() as u64).min(len)..(extent.end() as u64).min(len);
        if range.start >= range.end {
            return Ok(Outcome { doc_changed: false, selection: range, message: None });
        }
        self.run_effect_masked(i, params, range, lasso.feather_ms, |frame, hz| lasso.mask(frame, hz))
    }

    /// Applies effect `i` over `range` widened by `feather_ms`, blends wet and dry signals in the STFT domain
    /// using `mask(frame, hz)`, and commits the result as a single undo step remembered by Repeat Last Command.
    fn run_effect_masked(
        &mut self,
        i: u16,
        params: Vec<f64>,
        range: Range<u64>,
        feather_ms: f32,
        mask: impl Fn(usize, f32) -> f32,
    ) -> Result<Outcome, EditError> {
        let len = self.len();
        let doc = self.history.current().clone();
        let Some(effect) = effects::all().get(usize::from(i)) else {
            return Ok(Outcome { doc_changed: false, selection: range, message: None });
        };
        let pad = (feather_ms.max(0.0) * doc.sample_rate() as f32 / 1000.0).round() as u64;
        let widened = range.start.saturating_sub(pad)..range.end.saturating_add(pad).min(len);
        if widened.start >= widened.end {
            return Ok(Outcome { doc_changed: false, selection: range, message: None });
        }
        let channels = self.channels.within(doc.channel_count());
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let effect_edit = effects::apply(*effect, &params, &doc, widened.clone(), channels, self.crossfades, &cancel)?;
        let stft = Stft::new(8192, 50).map_err(EditError::Unsupported)?;
        let active = channels.active(doc.channel_count());
        let mut blended: Vec<Vec<f32>> = Vec::with_capacity(active.len());
        for &channel in &active {
            let count = (widened.end - widened.start) as usize;
            let untouched = read_padded(&doc, channel, widened.start as i64, count).map_err(EditError::Io)?;
            let processed = read_padded(&effect_edit.state, channel, widened.start as i64, count).map_err(EditError::Io)?;
            let out = blend_in_band(&stft, &untouched, &processed, widened.start as i64, doc.sample_rate(), &mask).map_err(EditError::Unsupported)?;
            blended.push(out);
        }
        let final_edit = edit::replace_range(&doc, widened.clone(), channels, effect.name(), self.crossfades, &cancel, |at, _input, output| {
            let offset = (at - widened.start) as usize;
            for (out, kept) in output.iter_mut().zip(&blended) {
                let take = out.len().min(kept.len().saturating_sub(offset));
                out[..take].copy_from_slice(&kept[offset..offset + take]);
            }
            Ok(())
        })?;
        let changed = !final_edit.is_noop();
        let label = final_edit.label.clone();
        self.history.push_edit(final_edit);
        self.last = Some(Repeat::Effect(i, params));
        Ok(Outcome { doc_changed: changed, selection: range, message: changed.then_some(label) })
    }
}
