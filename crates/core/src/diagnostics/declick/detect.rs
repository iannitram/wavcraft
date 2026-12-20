//! De-click scanner entry point and chunked detection loop.

mod pulse;

use std::io;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) use self::pulse::window_scale;
use self::pulse::{Lane, Open, settle};
use super::params::{GAP, HIGH_FLOOR, LOW_FLOOR, Params, WINDOW, invalid};
use crate::diagnostics::Region;
use crate::doc::DocState;
use crate::doc::edit::{ChannelMask, EditError};
use crate::store::BLOCK_FRAMES;

/// What a scan found.
#[derive(Debug, Clone, PartialEq)]
pub struct Scan {
    /// The clicks, in frame order (channel order within a frame).
    pub regions: Vec<Region>,
    /// True when the scan stopped at [`MAX_REGIONS`](super::params::MAX_REGIONS) before reaching the end of the range.
    pub truncated: bool,
}

/// Find the clicks of `channels` within `range` (empty: the whole file). A click wider than
/// [`MAX_REPAIR_WIDTH`](super::MAX_REPAIR_WIDTH) frames is still reported when it is within
/// `max_width_ms`; [`declick`](super::declick) leaves it alone.
pub fn scan(doc: &DocState, range: Range<u64>, channels: ChannelMask, params: &Params, cancel: &AtomicBool) -> Result<Scan, EditError> {
    params.validate().map_err(invalid)?;
    let len = doc.len_frames();
    let range = if range.start < range.end { range } else { 0..len };
    if range.end > len {
        return Err(EditError::OutOfRange { range, len });
    }
    let max_width = ((params.max_width_ms * f64::from(doc.sample_rate()) / 1000.0).round() as u64).max(1);
    let k_high = params.k_high();
    let (k_low_e, k_low_d) = (k_high / 3.0, k_high / 2.5);
    let active = channels.active(doc.channel_count());
    let mut lanes: Vec<Lane> =
        active.iter().map(|_| Lane { carry: Vec::new(), open: None, pending: Vec::new(), scale_e: 0.0, scale_d: 0.0 }).collect();
    let mut regions: Vec<Region> = Vec::new();
    let mut truncated = false;
    let mut buf = vec![0.0f32; BLOCK_FRAMES];
    let mut work: Vec<f32> = Vec::with_capacity(BLOCK_FRAMES + 2);
    let mut es: Vec<f32> = Vec::with_capacity(BLOCK_FRAMES);
    let mut ds: Vec<f32> = Vec::with_capacity(BLOCK_FRAMES);
    let mut sorted: Vec<f32> = Vec::with_capacity(WINDOW);

    let mut at = range.start;
    'outer: while at < range.end {
        if cancel.load(Ordering::Relaxed) {
            return Err(EditError::Cancelled);
        }
        let m = (range.end - at).min(BLOCK_FRAMES as u64) as usize;
        for (k, &c) in active.iter().enumerate() {
            if doc.read(c, at, &mut buf[..m])? != m {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length").into());
            }
            let lane = &mut lanes[k];
            work.clear();
            work.extend_from_slice(&lane.carry);
            work.extend_from_slice(&buf[..m]);
            // work[0] is frame `base`; centre j (1..len-1) is frame base + j.
            let base = at - lane.carry.len() as u64;
            es.clear();
            ds.clear();
            for j in 1..work.len().saturating_sub(1) {
                es.push(work[j - 1] - 2.0 * work[j] + work[j + 1]);
                ds.push(work[j] - work[j - 1]);
            }
            lane.carry.clear();
            let keep = work.len().min(2);
            lane.carry.extend_from_slice(&work[work.len() - keep..]);
            let first_centre = base + 1;
            for (w, win) in es.chunks(WINDOW).enumerate() {
                let dwin = &ds[w * WINDOW..w * WINDOW + win.len()];
                if win.len() >= 64 || lane.scale_e == 0.0 {
                    lane.scale_e = window_scale(win, &mut sorted);
                    lane.scale_d = window_scale(dwin, &mut sorted);
                }
                let hi_e = (k_high * lane.scale_e).max(HIGH_FLOOR);
                let lo_e = (k_low_e * lane.scale_e).max(LOW_FLOOR);
                let hi_d = (k_high * lane.scale_d).max(HIGH_FLOOR);
                let lo_d = (k_low_d * lane.scale_d).max(LOW_FLOOR);
                for (i, &e) in win.iter().enumerate() {
                    let idx = w * WINDOW + i;
                    let frame = first_centre + idx as u64;
                    let (me, d) = (f64::from(e.abs()), f64::from(dwin[i]));
                    let md = d.abs();
                    if me > lo_e || md > lo_d {
                        let x = work[idx + 1].abs();
                        let high = me > hi_e || md > hi_d;
                        match &mut lane.open {
                            Some(o) if frame - o.last <= GAP + 1 => {
                                o.last = frame;
                                o.high |= high;
                                o.peak = o.peak.max(x);
                                if md > o.step.abs() {
                                    o.step = d;
                                    o.step_scale = lane.scale_d;
                                }
                            }
                            slot => {
                                let done = slot.take();
                                *slot = Some(Open { first: frame, last: frame, high, peak: x, step: d, step_scale: lane.scale_d, parts: Vec::new() });
                                if done.is_some() && settle(doc, &mut regions, lane, c, done, max_width)? {
                                    truncated = true;
                                    break 'outer;
                                }
                            }
                        }
                    } else if let Some(o) = &lane.open
                        && frame - o.last > GAP
                    {
                        let done = lane.open.take();
                        if settle(doc, &mut regions, lane, c, done, max_width)? {
                            truncated = true;
                            break 'outer;
                        }
                    }
                }
            }
        }
        at += m as u64;
    }
    if !truncated {
        for (k, lane) in lanes.iter_mut().enumerate() {
            let done = lane.open.take();
            if done.is_some() && settle(doc, &mut regions, lane, active[k], done, max_width)? {
                truncated = true;
                break;
            }
            if settle(doc, &mut regions, lane, active[k], None, max_width)? {
                truncated = true;
                break;
            }
        }
    }
    regions.sort_by_key(|r| (r.start, r.channel));
    Ok(Scan { regions, truncated })
}
