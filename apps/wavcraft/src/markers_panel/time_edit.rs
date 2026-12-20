use std::ops::Range;

use wavcraft_core::actions::Editor;

/// Makes the typed `text` the new Start or End of marker `id` (one "Move Marker" step). Text that is
/// not a usable time changes nothing. Returns whether the marker moved.
pub fn commit_typed_extent(editor: &mut Editor, id: u64, edge: Edge, text: &str) -> bool {
    let doc = editor.history.current();
    let Some(m) = doc.markers().iter().find(|m| m.id == id) else {
        return false;
    };
    let (range, rate, len) = (m.start..m.end.max(m.start), doc.sample_rate(), doc.len_frames());
    match typed_extent(range, edge, text, rate, len) {
        Some(extent) => editor.set_marker_extent(id, extent),
        None => false,
    }
}

/// Which end of a marker's extent typed text sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
}

/// A run of ASCII digits as a number; None for an empty, signed or non-digit text.
fn digits(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) { None } else { s.parse().ok() }
}

/// Parses a time in the form the panel shows (`format_time`): `m:ss.mmm`, or `h:mm:ss.mmm` from an
/// hour on. Minutes and seconds are 0..=59; the fraction is one to three digits. Returns the frame
/// at `rate`; None for any other text, a zero rate, or a time too large to count.
pub(super) fn parse_time(text: &str, rate: u32) -> Option<u64> {
    if rate == 0 {
        return None;
    }
    let parts: Vec<&str> = text.trim().split(':').collect();
    let (hours, minutes, secs) = match parts.as_slice() {
        [m, s] => (0, digits(m)?, *s),
        [h, m, s] => (digits(h)?, digits(m)?, *s),
        _ => return None,
    };
    let (whole, fraction) = match secs.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (secs, None),
    };
    let sec = digits(whole)?;
    if minutes >= 60 || sec >= 60 {
        return None;
    }
    let ms = match fraction {
        None => 0,
        Some(f) if (1..=3).contains(&f.len()) => digits(f)?.checked_mul(10u64.pow(3 - f.len() as u32))?,
        Some(_) => return None,
    };
    let total_ms = ((hours.checked_mul(60)?.checked_add(minutes)?).checked_mul(60)?.checked_add(sec)?).checked_mul(1000)?.checked_add(ms)?;
    Some(total_ms.checked_mul(u64::from(rate))? / 1000)
}

/// The extent that typed `text` gives the marker covering `range`, in a file of `len` frames at
/// `rate`. The Start or the End moves to the typed time. None when the text is not a time, the time
/// is past the file, or it would put the end before the start. A start equal to the end is a point.
/// A point moves as a whole: typing its Start gives a point at the typed time.
pub(super) fn typed_extent(range: Range<u64>, edge: Edge, text: &str, rate: u32, len: u64) -> Option<Range<u64>> {
    let frame = parse_time(text, rate)?;
    if frame > len {
        return None;
    }
    match edge {
        Edge::Start if range.is_empty() => Some(frame..frame),
        Edge::Start if frame <= range.end => Some(frame..range.end),
        Edge::End if frame >= range.start => Some(range.start..frame),
        _ => None,
    }
}
