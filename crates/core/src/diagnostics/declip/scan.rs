use std::io;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use super::params::{MAX_REGIONS, Params, Scan};
use crate::diagnostics::Region;
use crate::doc::DocState;
use crate::doc::edit::{ChannelMask, EditError};
use crate::store::BLOCK_FRAMES;

fn invalid(why: String) -> EditError {
    EditError::Io(io::Error::new(io::ErrorKind::InvalidInput, why))
}

/// An open run while scanning one channel.
struct Open {
    start: u64,
    positive: bool,
    len: u64,
    peak: f32,
}

/// Find the clipped runs of `channels` within `range` (empty: the whole file).
pub fn scan(doc: &DocState, range: Range<u64>, channels: ChannelMask, params: &Params, cancel: &AtomicBool) -> Result<Scan, EditError> {
    params.validate().map_err(invalid)?;
    let len = doc.len_frames();
    let range = if range.start < range.end { range } else { 0..len };
    if range.end > len {
        return Err(EditError::OutOfRange { range, len });
    }
    let level = params.level();
    let min_run = u64::from(params.min_run);
    let active = channels.active(doc.channel_count());
    let mut regions: Vec<Region> = Vec::new();
    let mut open: Vec<Option<Open>> = active.iter().map(|_| None).collect();
    let mut buf = vec![0.0f32; BLOCK_FRAMES];
    let mut at = range.start;
    let mut truncated = false;
    // A finished run is kept when long enough; reports whether the cap stopped the scan.
    let close = |regions: &mut Vec<Region>, ch: usize, o: Open| -> bool {
        if o.len >= min_run {
            if regions.len() >= MAX_REGIONS {
                return true;
            }
            regions.push(Region { channel: ch, start: o.start, len: o.len, peak: o.peak });
        }
        false
    };
    'outer: while at < range.end {
        if cancel.load(Ordering::Relaxed) {
            return Err(EditError::Cancelled);
        }
        let m = (range.end - at).min(BLOCK_FRAMES as u64) as usize;
        for (k, &c) in active.iter().enumerate() {
            if doc.read(c, at, &mut buf[..m])? != m {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length").into());
            }
            for (i, &x) in buf[..m].iter().enumerate() {
                let hit = f64::from(x.abs()) >= level;
                let pos = x > 0.0;
                let slot = &mut open[k];
                match slot {
                    Some(o) if hit && o.positive == pos => {
                        o.len += 1;
                        o.peak = o.peak.max(x.abs());
                    }
                    _ => {
                        if let Some(o) = slot.take()
                            && close(&mut regions, c, o)
                        {
                            truncated = true;
                            break 'outer;
                        }
                        if hit {
                            *slot = Some(Open { start: at + i as u64, positive: pos, len: 1, peak: x.abs() });
                        }
                    }
                }
            }
        }
        at += m as u64;
    }
    if !truncated {
        for (k, slot) in open.iter_mut().enumerate() {
            if let Some(o) = slot.take()
                && close(&mut regions, active[k], o)
            {
                truncated = true;
                break;
            }
        }
    }
    regions.sort_by_key(|r| (r.start, r.channel));
    Ok(Scan { regions, truncated })
}
