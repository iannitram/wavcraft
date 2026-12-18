use crate::doc::edit::ChannelMask;

/// How far a zero-crossing adjust looks for a sign change (v1 D6: 10 ms).
pub const ZERO_CROSSING_REACH_MS: u64 = 10;

/// Which way a selection edge moves to find a zero crossing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toward {
    Left,
    Right,
}

/// The nearest zero crossing to `frame` on the side `toward`, at most `reach` frames away, or
/// None. A crossing at `i` means the signal changes sign between frames `i - 1` and `i` (or frame
/// `i` is exactly 0). `frame` itself never counts: an edge already on a crossing moves to the
/// next one, so pressing the key again steps on (Adobe: "to the next zero crossing"; Hyperion's
/// check of #7, 2026-10-19). The signal is the sum of the `channels` asked for,
/// so a stereo edge lands where the active channels' mix crosses (Audition's rule for stereo was
/// not seen; `docs/code-map.md`, Known differences).
pub fn zero_crossing(doc: &crate::doc::DocState, channels: ChannelMask, frame: u64, toward: Toward, reach: u64) -> std::io::Result<Option<u64>> {
    let len = doc.len_frames();
    if len < 2 {
        return Ok(None);
    }
    let frame = frame.min(len);
    // Frames [lo, hi) cover every pair (i - 1, i) the search can look at.
    let (lo, hi) = match toward {
        Toward::Left => (frame.saturating_sub(reach).saturating_sub(1), (frame + 1).min(len)),
        Toward::Right => (frame.saturating_sub(1), (frame + reach + 1).min(len)),
    };
    let mut mix = vec![0.0f64; (hi - lo) as usize];
    let mut buf = vec![0.0f32; mix.len()];
    for ch in (0..doc.channel_count()).filter(|&c| channels.contains(c)) {
        let got = doc.read(ch, lo, &mut buf)?;
        for (m, v) in mix.iter_mut().zip(&buf[..got]) {
            *m += f64::from(*v);
        }
    }
    let at = |i: u64| mix[(i - lo) as usize];
    let crosses = |i: u64| i > lo && i < hi && (at(i) == 0.0 || (at(i - 1) < 0.0) != (at(i) < 0.0));
    let found = match toward {
        Toward::Left => (frame.saturating_sub(reach)..frame).rev().find(|&i| crosses(i)),
        Toward::Right => (frame + 1..=(frame + reach).min(len - 1)).find(|&i| crosses(i)),
    };
    Ok(found)
}
