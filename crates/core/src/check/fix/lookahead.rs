use std::ops::Range;
use std::sync::atomic::AtomicBool;

use crate::doc::DocState;
use crate::doc::edit::{self, Crossfades, Edit, EditError};
use crate::effects::{self, RunContext};

/// Run a stateful `effect` that delays its audio by `delay` frames, so the range comes out aligned.
/// The edit covers exactly `range`: the first `delay` frames of output (silence) are dropped after
/// feeding the effect from the range start, and the `delay` frames past the range end are read from
/// the document (zeros past its end) so the range's last frames get their lookahead; their output is
/// not written. Nothing outside `range` changes and the length is unchanged.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_with_lookahead(
    effect: &dyn effects::Effect,
    params: &[f64],
    doc: &DocState,
    range: Range<u64>,
    channels: edit::ChannelMask,
    crossfades: Crossfades,
    cancel: &AtomicBool,
    delay: u64,
) -> Result<Edit, EditError> {
    let active = channels.active(doc.channel_count());
    let ctx = RunContext { doc, range: range.clone(), channels: active.clone(), sample_rate: doc.sample_rate() };
    let mut run = effect
        .begin(params, &ctx)
        .map_err(EditError::Io)?
        .ok_or_else(|| EditError::Unsupported(format!("{} keeps no state to align", effect.name())))?;
    let len = doc.len_frames();
    let mut fed = range.start;
    let mut feed = |n: usize, out: &mut [&mut [f32]]| -> std::io::Result<()> {
        let mut input = vec![vec![0.0f32; n]; active.len()];
        for (buf, &c) in input.iter_mut().zip(&active) {
            if fed < len {
                let want = (len - fed).min(n as u64) as usize;
                doc.read(c, fed, &mut buf[..want]).map_err(|e| std::io::Error::other(format!("{e:?}")))?;
            }
        }
        let ins: Vec<&[f32]> = input.iter().map(Vec::as_slice).collect();
        run.process(fed.min(len.saturating_sub(1)), &ins, out)?;
        fed += n as u64;
        Ok(())
    };
    let n = delay as usize;
    let mut sink = vec![vec![0.0f32; n]; active.len()];
    let mut warmed = false;
    edit::replace_range(doc, range.clone(), channels, effect.name(), crossfades, cancel, |_, _, output| {
        if !warmed {
            let mut sinks: Vec<&mut [f32]> = sink.iter_mut().map(Vec::as_mut_slice).collect();
            feed(n, &mut sinks)?;
            warmed = true;
        }
        feed(output.first().map_or(0, |o| o.len()), output)
    })
}
