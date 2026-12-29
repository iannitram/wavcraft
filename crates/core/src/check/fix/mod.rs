//! The suggested fix for a finding (K4): one [`Fix`] that an existing tool can run on the finding's
//! range and channels. Pure: [`suggest`] reads a [`Finding`] and changes no document. Applying a
//! fix is another step (K4.4).
//!
//! - Loudness drift: Amplify by the opposite of the finding's value, so a stretch 8 LU louder than
//!   the file goes down 8 dB and one 8 LU quieter goes up 8 dB.
//! - Dead air: Delete the range.
//! - Mains hum: DeHummer at the finding's mains frequency (50 or 60 Hz, `Finding::value`), 5
//!   harmonics, Q 30, gain -40 dB, slope 0%, Output Hum Only off, on the finding's range and channels. A value outside 40 to 70 Hz
//!   gives no fix. Noise Reduction is not used: its broadband gate cuts speech (K4.5).
//! - Plosive: High-Pass Filter at [`PLOSIVE_CUTOFF_HZ`] and 24 dB per octave.
//! - DC offset: Remove DC Offset.
//! - Clipping: DeClipper at its default settings (`threshold_db` -0.1, `min_run` 3) on the finding's
//!   range and channels (Q10, Q11: a release build may offer and run it). A run longer than
//!   [`declip::MAX_REPAIR_RUN`] frames is a held level, not a clipped peak, and DeClipper leaves it
//!   alone: [`apply`] then returns an edit for which [`Edit::is_noop`] is true. That is how a
//!   caller learns "not fixable"; it must not push such an edit as a History step.
//! - True peak: the Dynamics limiter alone (compressor and expander off, limiter on) with
//!   `limit_db` at [`TRUE_PEAK_CEILING_DB`] minus the finding's largest local intersample excess
//!   (`Finding::excess_db`) minus [`TRUE_PEAK_MARGIN_DB`], so the limiter's sample ceiling puts the
//!   true peak at or under the ceiling. `None` when that `limit_db` is outside the effect's range or
//!   not finite. Label "Limiter", Audition's word for that section of Dynamics. Two pads widen the
//!   range, each added in one place: [`suggest`] pads the finding's range by
//!   [`TRUE_PEAK_SUPPORT_FRAMES`] on each side (the interpolator reads that many neighbours, so they
//!   shape the peak too); [`apply`] then pads that by the crossfade edge length (+1 frame), because
//!   `replace_range` crossfades the first and last edge frames of the written range with the old
//!   audio and `suggest` does not know the `Crossfades`; the result is clamped to the document. So
//!   the finding and its support frames get full weight. The limiter delays its audio by its
//!   lookahead ([`LIMITER_LOOKAHEAD_MS`]); [`apply`] feeds it ahead of the range and writes back
//!   only the (padded) range, aligned to the original (see `apply_with_lookahead`): the lookahead
//!   does not change the written range.
//!
//! Order: the declip comes before the true-peak fix. A clipped plateau is also a true-peak over, and
//! DeClipper redraws it (often higher, as the real peak); limiting first would flatten the plateau
//! further and DeClipper would then find no clipped run to redraw. After the declip, rescan: the
//! true-peak findings left are the ones to fix.
//!
//! [`Finding`]: super::Finding
//! [`declip::MAX_REPAIR_RUN`]: crate::diagnostics::declip::MAX_REPAIR_RUN
//! [`Edit::is_noop`]: crate::doc::edit::Edit::is_noop

mod apply;
mod lookahead;
mod suggest;
mod types;

#[cfg(test)]
mod tests;

pub use apply::{apply, apply_with_progress};
pub use suggest::suggest;
pub use types::{
    ALL_CHANNELS, ChannelMask, Fix, LIMITER_LOOKAHEAD_MS, Operation, PLOSIVE_CUTOFF_HZ, PLOSIVE_SLOPE_CHOICE, TRUE_PEAK_CEILING_DB,
    TRUE_PEAK_MARGIN_DB, TRUE_PEAK_SUPPORT_FRAMES,
};
