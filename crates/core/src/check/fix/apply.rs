use std::sync::atomic::{AtomicBool, Ordering};

use super::lookahead::apply_with_lookahead;
use super::types::{Fix, Operation};
use crate::diagnostics::declip;
use crate::doc::DocState;
use crate::doc::edit::{self, Crossfades, Edit, EditError};
use crate::effects::{self, Params};

/// Run `fix` on `doc` as one undoable edit, on the fix's range and channels. The edit keeps the
/// document's length and changes no frame outside the fix's range (clamped to the document; the
/// limiter fix also widens it by the crossfade edge, see the module doc). A fix whose range is empty
/// once clamped (past the end, or reversed) is a stale finding: every operation refuses it with
/// [`EditError::Unsupported`] and changes nothing (DeClipper would take an empty range as the whole
/// file). A Clipping fix on a held level (a run past DeClipper's repair limit) gives an edit with
/// [`Edit::is_noop`] true: not fixable.
pub fn apply(doc: &DocState, fix: &Fix, crossfades: Crossfades, cancel: &AtomicBool) -> Result<Edit, EditError> {
    apply_with_progress(doc, fix, crossfades, cancel, &mut |_| {})
}

/// [`apply`] that reports progress (0.0 to 1.0) to `progress`. The progress is staged, not
/// per-frame: neither `edit::delete` nor `effects::apply` exposes a hook, so it is 0.0 at the
/// start, 0.5 once the fix is resolved and checked (the work starts), and 1.0 when it is done.
///
/// `cancel` is checked before the work and, for a Delete (which cannot be stopped part way, and
/// whose signature has no flag), again after it: a set flag gives [`EditError::Cancelled`] and the
/// edit is dropped, so no History step is made. An effect and DeClipper check the flag themselves.
pub fn apply_with_progress(
    doc: &DocState,
    fix: &Fix,
    crossfades: Crossfades,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64),
) -> Result<Edit, EditError> {
    progress(0.0);
    if cancel.load(Ordering::Relaxed) {
        return Err(EditError::Cancelled);
    }
    let clamped = fix.range.start.min(doc.len_frames())..fix.range.end.min(doc.len_frames());
    if clamped.is_empty() {
        return Err(EditError::Unsupported("the finding is outside the document: scan again".into()));
    }
    let fix = &Fix { range: clamped, ..fix.clone() };
    let channels = edit::ChannelMask::from_bits(fix.channels).within(doc.channel_count());
    let edit = match &fix.operation {
        Operation::Delete => {
            progress(0.5);
            let edit = edit::delete(doc, fix.range.clone(), channels, crossfades)?;
            if cancel.load(Ordering::Relaxed) {
                return Err(EditError::Cancelled);
            }
            edit
        }
        Operation::Effect { id, settings } => {
            let effect = effects::find(id).ok_or_else(|| EditError::Unsupported(format!("no effect {id:?}")))?;
            let descs = effect.parameters();
            let mut params = Params::defaults(effect);
            for &(key, value) in settings {
                let i = descs
                    .iter()
                    .position(|p| p.id == key)
                    .ok_or_else(|| EditError::Unsupported(format!("{} has no setting {key:?}", effect.name())))?;
                params[i] = value;
            }
            effects::validate(effect, &params).map_err(EditError::Unsupported)?;
            let delay =
                descs.iter().position(|p| p.id == "lookahead_ms").map_or(0, |i| (params[i] * f64::from(doc.sample_rate()) / 1000.0).round() as u64);
            progress(0.5);
            if delay > 0 {
                // The limiter: pad by the edge crossfade (+1, as DeClip's `write_fixes` does) so the
                // finding and its support frames are past the fade-in and before the fade-out.
                let edge = Crossfades::frames(crossfades.edge, doc.sample_rate()).saturating_add(1);
                let range = fix.range.start.saturating_sub(edge)..fix.range.end.saturating_add(edge).min(doc.len_frames());
                apply_with_lookahead(effect, &params, doc, range, channels, crossfades, cancel, delay)?
            } else {
                effects::apply(effect, &params, doc, fix.range.clone(), channels, crossfades, cancel)?
            }
        }
        Operation::DeClip { threshold_db, min_run } => {
            let params = declip::Params { threshold_db: *threshold_db, min_run: *min_run };
            params.validate().map_err(EditError::Unsupported)?;
            progress(0.5);
            declip::declip(doc, fix.range.clone(), channels, &params, crossfades, cancel)?.edit
        }
    };
    progress(1.0);
    Ok(edit)
}
