use std::sync::atomic::AtomicBool;

use wavcraft_core::DocState;
use wavcraft_core::analysis::freq::{self, FftWindow};
use wavcraft_core::doc::edit::ChannelMask;

use super::DEFAULT_FFT;

/// The control channel's `FREQ [fft=4096] [window=hann] [start end]`: the peak of each channel.
/// With `start end` (frames) it averages that range, else the selection if there is one, else it
/// looks at the cursor's moment.
pub fn control(doc: &DocState, channels: ChannelMask, selection: std::ops::Range<u64>, args: &str) -> String {
    let (mut fft, mut window, mut range) = (DEFAULT_FFT, FftWindow::Hann, None);
    let mut nums = Vec::new();
    for tok in args.split_whitespace() {
        if let Some(v) = tok.strip_prefix("fft=") {
            match v.parse() {
                Ok(n) => fft = n,
                Err(_) => return format!("ERR bad fft size {v:?}"),
            }
        } else if let Some(v) = tok.strip_prefix("window=") {
            match FftWindow::parse(v) {
                Some(w) => window = w,
                None => return format!("ERR window must be hann, blackman or rectangular, not {v:?}"),
            }
        } else if let Ok(n) = tok.parse::<u64>() {
            nums.push(n);
        } else {
            return format!("ERR FREQ [fft=N] [window=W] [start end]: cannot read {tok:?}");
        }
    }
    match nums[..] {
        [] => {}
        [a, b] => range = Some(a..b),
        _ => return "ERR FREQ [fft=N] [window=W] [start end]".to_string(),
    }
    let range = range.or_else(|| (selection.end > selection.start).then(|| selection.clone()));
    let never = AtomicBool::new(false);
    let result = match &range {
        Some(r) => freq::scan(doc, r.clone(), channels, fft, window, &never).map(|o| o.map(|s| (s, format!("range={}-{}", r.start, r.end)))),
        None => freq::spectrum_at(doc, selection.start, channels, fft, window).map(|s| Some((s, format!("at={}", selection.start)))),
    };
    match result {
        Ok(Some((sp, what))) => {
            let mut out = format!("OK {what} fft={fft} window={}", window.name().to_ascii_lowercase());
            for (i, id) in sp.channel_ids.iter().enumerate() {
                match sp.peak(i, 20.0, sp.sample_rate as f32 / 2.0) {
                    Some(p) => out.push_str(&format!(" ch{}={:.1}Hz/{:.1}dB", id + 1, p.hz, p.db)),
                    None => out.push_str(&format!(" ch{}=-", id + 1)),
                }
            }
            out
        }
        Ok(None) => "ERR cancelled".to_string(),
        Err(e) => format!("ERR {e}"),
    }
}
