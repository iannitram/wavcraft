use crate::spectrogram::Samples;

use super::{Config, Finding, Kind, Severity, Sink, Ticker};

/// An open DC stretch: frames `start..end` whose window means share one sign.
struct DcRun {
    start: u64,
    end: u64,
    sum: f64,
    frames: u64,
    positive: bool,
}

fn dc_close(run: DcRun, channel: usize, cfg: &Config, sink: &mut Sink) {
    if run.frames >= cfg.ms(cfg.dc_min_ms) {
        sink.push(Finding {
            kind: Kind::DcOffset,
            severity: Severity::Warning,
            channel: Some(channel),
            start: run.start,
            end: run.end,
            value: run.sum / run.frames as f64,
            excess_db: 0.0,
        });
    }
}

pub(super) fn dc_pass(src: &dyn Samples, channel: usize, cfg: &Config, sink: &mut Sink, tick: &mut Ticker) -> Option<()> {
    let len = src.len() as u64;
    let window = cfg.ms(cfg.dc_window_ms).max(1);
    let mut buf = vec![0f32; window as usize];
    let mut run: Option<DcRun> = None;
    let mut pos = 0u64;
    while pos < len {
        let n = window.min(len - pos) as usize;
        src.read(pos as usize, &mut buf[..n]);
        let sum: f64 = buf[..n].iter().map(|&x| f64::from(x)).sum();
        let mean = sum / n as f64;
        let end = pos + n as u64;
        if mean.abs() >= cfg.dc_threshold {
            let positive = mean > 0.0;
            if let Some(r) = run.as_mut().filter(|r| r.positive == positive) {
                r.end = end;
                r.sum += sum;
                r.frames += n as u64;
            } else {
                if let Some(r) = run.take() {
                    dc_close(r, channel, cfg, sink);
                }
                run = Some(DcRun { start: pos, end, sum, frames: n as u64, positive });
            }
        } else if let Some(r) = run.take() {
            dc_close(r, channel, cfg, sink);
        }
        pos = end;
        tick.step(n as u64)?;
    }
    if let Some(r) = run.take() {
        dc_close(r, channel, cfg, sink);
    }
    Some(())
}
