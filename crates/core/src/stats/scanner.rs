use std::io;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::doc::DocState;

use super::channel_scan::ChannelScan;
use super::types::{RmsSettings, SCAN_CHUNK_FRAMES, Stats};

/// [`scan`] with RMS settings (A315): the window from `settings.window_ms`, the mean taken out of
/// the RMS values when `settings.account_for_dc` is set. With `RmsSettings::default()` it gives
/// exactly what [`scan`] gives.
pub fn scan_with(
    state: &DocState,
    range: Range<u64>,
    settings: &RmsSettings,
    progress: &mut dyn FnMut(f64),
    cancel: &AtomicBool,
) -> io::Result<Option<Stats>> {
    let len = state.len_frames();
    let start = range.start.min(len);
    let end = range.end.clamp(start, len);
    let rate = state.sample_rate();
    let window_frames = (u64::from(rate) * u64::from(settings.window_ms) / 1000).max(1);
    let n = state.channel_count();
    let mut scans: Vec<ChannelScan> = (0..n).map(|_| ChannelScan::new(start, window_frames).with_account_for_dc(settings.account_for_dc)).collect();
    let mut buf = vec![0.0f32; SCAN_CHUNK_FRAMES];
    let mut at = start;
    while at < end {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let want = ((end - at) as usize).min(SCAN_CHUNK_FRAMES);
        for (ch, s) in scans.iter_mut().enumerate() {
            let got = state.read(ch, at, &mut buf[..want])?;
            if got < want {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the document ended early"));
            }
            s.add(&buf[..want]);
        }
        at += want as u64;
        progress((at - start) as f64 / (end - start) as f64);
    }
    progress(1.0);
    let dynamic_range_db = scans.iter().map(ChannelScan::dynamic_range_db).collect();
    let channels = scans.into_iter().map(ChannelScan::finish).collect();
    Ok(Some(Stats { range: start..end, sample_rate: rate, window_frames, channels, dynamic_range_db }))
}

/// Measure `range` of `state` (clamped to the document) in 64 K-frame chunks. `progress` gets
/// 0..=1; `Ok(None)` when `cancel` was set. An empty range measures nothing and gives zeros.
pub fn scan(state: &DocState, range: Range<u64>, window_ms: u32, progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> io::Result<Option<Stats>> {
    scan_with(state, range, &RmsSettings { window_ms, ..RmsSettings::default() }, progress, cancel)
}
