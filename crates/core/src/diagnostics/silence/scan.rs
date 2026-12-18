//! Streamed sample-peak scan for quiet stretches.

use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::doc::DocState;
use crate::doc::edit::{ChannelMask, EditError};
use crate::store::BLOCK_FRAMES;

use super::types::{MAX_STRETCHES, SilenceError, SilenceParams, Stretch, ms_to_frames};

/// The quiet stretches of `range` (the whole file when empty), judged on the peak over the
/// channels in `channels`. Frames are in the document's own numbering.
pub fn scan_silence(
    doc: &DocState,
    range: Range<u64>,
    channels: ChannelMask,
    p: &SilenceParams,
    cancel: &AtomicBool,
) -> Result<Vec<Stretch>, SilenceError> {
    p.check()?;
    let len = doc.len_frames();
    let range = if range.start < range.end { range.start.min(len)..range.end.min(len) } else { 0..len };
    let active = channels.active(doc.channel_count());
    if active.is_empty() || range.is_empty() {
        return Ok(Vec::new());
    }
    let limit = 10f64.powf(p.threshold_db / 20.0) as f32;
    let min_frames = ms_to_frames(p.min_len_ms, doc.sample_rate()).max(1);
    let mut peak = vec![0.0f32; BLOCK_FRAMES];
    let mut buf = vec![0.0f32; BLOCK_FRAMES];
    let mut out = Vec::new();
    let mut run: Option<u64> = None;
    let close = |out: &mut Vec<Stretch>, start: u64, end: u64| -> Result<(), SilenceError> {
        if end - start >= min_frames {
            if out.len() >= MAX_STRETCHES {
                return Err(SilenceError::TooMany);
            }
            out.push(Stretch { start, len: end - start });
        }
        Ok(())
    };
    let mut at = range.start;
    while at < range.end {
        if cancel.load(Ordering::Relaxed) {
            return Err(EditError::Cancelled.into());
        }
        let m = (range.end - at).min(BLOCK_FRAMES as u64) as usize;
        peak[..m].fill(0.0);
        for &c in &active {
            let got = doc.read(c, at, &mut buf[..m])?;
            if got != m {
                return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "document shorter than its length").into());
            }
            for (pk, v) in peak[..m].iter_mut().zip(&buf[..m]) {
                // A NaN sample counts as loud: it is not silence.
                let a = if v.is_nan() { f32::INFINITY } else { v.abs() };
                if a > *pk {
                    *pk = a;
                }
            }
        }
        for (i, &pk) in peak[..m].iter().enumerate() {
            let quiet = pk < limit;
            match (quiet, run) {
                (true, None) => run = Some(at + i as u64),
                (false, Some(s)) => {
                    close(&mut out, s, at + i as u64)?;
                    run = None;
                }
                _ => {}
            }
        }
        at += m as u64;
    }
    if let Some(s) = run {
        close(&mut out, s, range.end)?;
    }
    Ok(out)
}
