//! In-memory mixdown rendering for Bounce To New Track.

use soundcraft_mix::{RangeRender, main_channels};
use soundcraft_model::Session;

use crate::multitrack::MtError;

use super::prepare::{MixdownOptions, RENDER_BLOCK, fail, prepare};

/// Render `session` as [`mixdown`](super::mixdown) does, into RAM (Bounce To New Track): the
/// planes and the timeline sample they start at. Refused past `max_samples` (frames times
/// channels).
pub fn render_to_buffer(session: &Session, opts: &MixdownOptions, max_samples: u64) -> Result<(Vec<Vec<f32>>, i64), MtError> {
    let (s, span) = prepare(session, opts)?;
    let nch = main_channels(&s);
    if nch == 0 {
        return fail("the session has no output channels");
    }
    if span.len().max(0) as u64 * nch as u64 > max_samples {
        return fail("the range is too long to bounce in memory; mix it down to a new file instead");
    }
    let mut planes: Vec<Vec<f32>> = vec![Vec::with_capacity(usize::try_from(span.len()).unwrap_or(0)); nch];
    let mut render = RangeRender::new(&s, None, span, RENDER_BLOCK);
    while let Some((chunk, n)) = render.next_block(&s) {
        for (plane, c) in planes.iter_mut().zip(chunk) {
            plane.extend_from_slice(c.get(..n).unwrap_or_default());
        }
    }
    if planes.first().is_none_or(Vec::is_empty) {
        return fail("the mix is empty");
    }
    Ok((planes, span.start))
}
