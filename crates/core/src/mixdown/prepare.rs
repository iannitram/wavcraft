//! Mixdown options and session/range preparation.

use soundcraft_model::time::Range;
use soundcraft_model::{ClipId, Session};

use crate::multitrack::MtError;
use crate::store::StoreOptions;

/// Frames the engine renders per call.
pub(super) const RENDER_BLOCK: usize = 4096;

/// What to mix down.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MixdownOptions {
    /// Only these clips (C188); `None` mixes every clip. An empty list is refused.
    pub only_clips: Option<Vec<ClipId>>,
    /// Scale the result so its highest peak is this many dB (at most 0) below full scale (C193).
    pub normalize_db: Option<f32>,
    /// Only this stretch of the timeline, in samples (Audition's Mixdown Session to New File >
    /// Time Selection); `None` runs from the session start to the end of the last clip mixed.
    pub range: Option<(i64, i64)>,
    /// Store options for the mixdown document (including a shared block cache).
    pub store: StoreOptions,
}

pub(super) fn fail<T>(s: impl Into<String>) -> Result<T, MtError> {
    Err(MtError(s.into()))
}

/// The session to render (unpicked clips muted) and the stretch of time to render.
pub(super) fn prepare(session: &Session, opts: &MixdownOptions) -> Result<(Session, Range), MtError> {
    let mut s = session.clone();
    if let Some(keep) = &opts.only_clips {
        if keep.is_empty() {
            return fail("no clips are selected");
        }
        let mut found = 0;
        for t in &mut s.tracks {
            if let Some(pl) = t.playlist_mut() {
                for c in &mut pl.clips {
                    if keep.contains(&c.id) {
                        found += 1;
                    } else {
                        c.muted = true;
                    }
                }
            }
        }
        if found == 0 {
            return fail("none of the selected clips is in the session");
        }
    }
    if crate::multitrack::clip_ops::needs_render_prep(&s) {
        crate::multitrack::clip_ops::prepare_render_session(&mut s);
    }
    if let Some(db) = opts.normalize_db
        && !(db.is_finite() && db <= 0.0)
    {
        return fail("normalize to a peak of 0 dB or lower");
    }
    if let Some((a, b)) = opts.range {
        if a < 0 || b <= a {
            return fail("make a time selection first");
        }
        return Ok((s, Range::new(a, b)));
    }
    // The end is that of the clips mixed (selected only, if so), not of the whole session.
    let end = s
        .tracks
        .iter()
        .filter_map(|t| t.playlist())
        .flat_map(|p| p.clips.iter())
        .filter(|c| !c.muted && c.is_audio())
        .map(|c| c.start + c.length)
        .max()
        .unwrap_or(0);
    if end <= 0 {
        return fail("the session has no audio to mix down");
    }
    Ok((s, Range::new(0, end)))
}
