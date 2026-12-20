//! Time and timecode formatting helpers for the multitrack timeline and transport readout.

pub(in super::super) fn format_mt_time(secs: f64) -> String {
    let s = secs.max(0.0);
    let mins = (s / 60.0).floor() as u64;
    let rem = s - (mins as f64) * 60.0;
    format!("{mins}:{rem:02.0}")
}

pub(super) fn format_mt_timecode(secs: f64) -> String {
    let s = secs.max(0.0);
    let mins = (s / 60.0).floor() as u64;
    let rem = s - (mins as f64) * 60.0;
    format!("{mins}:{rem:06.3}")
}
