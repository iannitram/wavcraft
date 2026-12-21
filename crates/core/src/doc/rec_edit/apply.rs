//! Applying a recorded take to a document, with optional latency offset compensation.

use super::super::DocState;
use super::super::edit::{self, Change, ChannelMask, Crossfades, Edit, EditError, PasteAt};
use super::{PUNCH_IN, RECORD, RECORD_OVER, RecMode, RecPlan, RecTarget};

/// The one edit that brings the finished `take` (opened from its file, so in a store of its own)
/// into `doc` as `plan` says. The document is not touched; the caller pushes the [`Edit`] as a
/// single history step. A take at another sample rate is refused ([`EditError::SampleRate`]).
pub fn apply_take(doc: &DocState, take: &DocState, plan: &RecPlan, xf: Crossfades) -> Result<Edit, EditError> {
    apply_take_with_offset(doc, take, plan, xf, 0)
}

/// The largest record offset accepted, in milliseconds.
pub const MAX_OFFSET_MS: u32 = 2000;

/// How many frames at `rate` a record offset of `ms` milliseconds is (rounded to the nearest).
pub fn offset_frames(ms: u32, rate: u32) -> u64 {
    (u64::from(ms) * u64::from(rate) + 500) / 1000
}

/// The record offset to use: the preference when the owner set one, else what the device
/// reported (microseconds, rounded to milliseconds), else 0. Never above [`MAX_OFFSET_MS`].
pub fn resolve_offset_ms(preference: Option<u32>, reported_us: Option<u64>) -> u32 {
    let ms = preference.unwrap_or_else(|| reported_us.map_or(0, |us| ((us + 500) / 1000).min(u64::from(MAX_OFFSET_MS)) as u32));
    ms.min(MAX_OFFSET_MS)
}

/// [`apply_take`] with latency compensation (C010, C050): what the input delivered arrived
/// `offset_frames` later than what was heard, so the first `offset_frames` of the take are left
/// out and the rest is placed where the take began. The take file itself is not changed. A take
/// no longer than the offset places nothing (the edit is a no-op). A punch-in's take should
/// have been recorded `offset_frames` longer ([`RecPlan::limit_frames_with_offset`]).
pub fn apply_take_with_offset(doc: &DocState, take: &DocState, plan: &RecPlan, xf: Crossfades, offset_frames: u64) -> Result<Edit, EditError> {
    let skip = offset_frames.min(take.len_frames());
    let len = doc.len_frames();
    let mask = plan.mask(doc.channel_count());
    // One channel takes the take's first channel; both take the take as it is.
    let source_channels = if plan.target == RecTarget::Both { ChannelMask::ALL } else { ChannelMask::only(0) };
    let mut n = take.len_frames() - skip;
    let (cursor, sel) = (plan.cursor.min(len), plan.selection.start.min(len)..plan.selection.end.min(len));
    let (at, label) = match plan.mode {
        RecMode::Insert => (PasteAt::Insert(cursor), RECORD),
        RecMode::Replace if sel.start < sel.end => (PasteAt::Replace(sel), RECORD_OVER),
        RecMode::Replace => {
            // Over a cursor the file never grows: the take is cut where the file ends.
            n = n.min(len - cursor);
            (PasteAt::Replace(cursor..cursor + n), RECORD_OVER)
        }
        RecMode::Punch => {
            n = n.min(sel.end.saturating_sub(sel.start));
            (PasteAt::Replace(sel.start..sel.start.saturating_add(n).min(sel.end)), PUNCH_IN)
        }
    };
    let clip = edit::copy(take, skip..skip + n, source_channels)?;
    let mut out = edit::paste(doc, at, &clip, mask, xf)?;
    if out.change != Change::None {
        out.label = label.to_string();
    }
    Ok(out)
}
