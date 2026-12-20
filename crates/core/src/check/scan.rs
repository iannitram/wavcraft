use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::doc::DocState;
use crate::document::StoreChannel;
use crate::spectrogram::Samples;

use super::true_peak::{HALF_TAPS, kernel, local_excess_db, true_peak_at, true_peak_db_range};
use super::{CHUNK_FRAMES, Config, Finding, Kind, MAX_FINDINGS, Report, Severity, dc, drift, hum, plosive};

/// Scan `channels` (all the same length; the shortest one counts) for every detector.
pub fn scan(channels: &[&dyn Samples], cfg: &Config) -> Report {
    scan_with(channels, cfg, &AtomicBool::new(false), &mut |_| {}).unwrap_or_else(|| Report { findings: Vec::new(), truncated: false })
}

/// [`scan`] that stops when `cancel` is set (giving `None`) and reports its progress, 0 to 1,
/// to `progress`. The flag is checked before any work and once per chunk or analysis window; a
/// scan cancelled before it starts never calls `progress`. The last value reported is 1.0.
pub fn scan_with(channels: &[&dyn Samples], cfg: &Config, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> Option<Report> {
    let len = channels.iter().map(|c| c.len()).min().unwrap_or(0) as u64;
    let mut sink = Sink::default();
    let mut carry: Vec<Carry> = channels.iter().map(|_| Carry::default()).collect();
    let mut silence: Option<(u64, f32)> = None;
    let quiet = 10f32.powf((cfg.silence_threshold_db / 20.0) as f32);
    let silence_min = cfg.ms(cfg.silence_min_ms);
    let merge_gap = cfg.ms(cfg.true_peak_merge_ms);
    let ceiling = 10f32.powf((cfg.true_peak_ceiling_dbtp / 20.0) as f32);
    let kernel = kernel();
    let mut buf = vec![0f32; CHUNK_FRAMES + 2 * HALF_TAPS];
    let mut frame_peak = vec![0f32; CHUNK_FRAMES];

    let mut start = 0u64;
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    while start < len {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let n = (len - start).min(CHUNK_FRAMES as u64) as usize;
        frame_peak[..n].fill(0.0);
        for (c, src) in channels.iter().enumerate() {
            // buf[j] is the source frame start - HALF_TAPS + j; frame i of the chunk is buf[i + HALF_TAPS].
            read_padded(*src, start as i64 - HALF_TAPS as i64, &mut buf[..n + 2 * HALF_TAPS]);
            let cy = &mut carry[c];
            for i in 0..n {
                let f = start + i as u64;
                let x = buf[i + HALF_TAPS];
                frame_peak[i] = frame_peak[i].max(x.abs());

                if x.abs() >= cfg.clip_level {
                    cy.clip = Some(match cy.clip {
                        Some((s, count, top)) => (s, count + 1, top.max(x.abs())),
                        None => (f, 1, x.abs()),
                    });
                } else if let Some((s, _, top)) = cy.clip.take().filter(|&(_, count, _)| count >= cfg.min_clip_run) {
                    sink.push(clip_finding(c, s, f, top));
                }

                let peak = true_peak_at(&buf, i + HALF_TAPS, &kernel);
                if peak > ceiling {
                    match cy.tp {
                        Some((first, last, top)) if f <= last + merge_gap => {
                            cy.tp = Some((first, f, top.max(peak)));
                        }
                        previous => {
                            if let Some((first, last, top)) = previous {
                                sink.push(true_peak_finding(c, first, last + 1, top));
                            }
                            cy.tp = Some((f, f, peak));
                        }
                    }
                }
            }
        }

        for (i, &p) in frame_peak[..n].iter().enumerate() {
            let f = start + i as u64;
            if p < quiet {
                silence = Some(match silence {
                    Some((s, top)) => (s, top.max(p)),
                    None => (f, p),
                });
            } else if let Some((s, top)) = silence.take().filter(|&(s, _)| f - s >= silence_min) {
                sink.push(dead_air_finding(s, f, top));
            }
        }
        start += n as u64;
        progress(0.5 * start as f64 / len as f64);
    }

    for (c, cy) in carry.iter().enumerate() {
        if let Some((s, _, top)) = cy.clip.filter(|&(_, count, _)| count >= cfg.min_clip_run) {
            sink.push(clip_finding(c, s, len, top));
        }
        if let Some((first, last, top)) = cy.tp {
            sink.push(true_peak_finding(c, first, last + 1, top));
        }
    }
    if let Some((s, top)) = silence.filter(|&(s, _)| len - s >= silence_min) {
        sink.push(dead_air_finding(s, len, top));
    }
    // The true peak detector above finds the stretches; the value the finding reports is the
    // meter's true peak over that stretch, the same code `loudness::measure` uses.
    for finding in &mut sink.findings {
        if finding.kind == Kind::TruePeak {
            let Some(src) = finding.channel.and_then(|c| channels.get(c)) else { continue };
            let range = finding.start..finding.end;
            finding.value = true_peak_db_range(*src, range.clone(), cfg.sample_rate, cancel)?;
            finding.excess_db = local_excess_db(*src, range, cancel)?;
        }
    }
    // Each channel's DC, hum and plosive passes and the drift pass read the file once each.
    let total = len.saturating_mul(3 * channels.len() as u64 + 1);
    let mut tick = Ticker { cancel, progress, done: 0, total };
    for (c, src) in channels.iter().enumerate() {
        dc::dc_pass(*src, c, cfg, &mut sink, &mut tick)?;
        hum::hum_pass(*src, c, cfg, &mut sink, &mut tick)?;
        plosive::plosive_pass(*src, c, cfg, &mut sink, &mut tick)?;
    }
    drift::drift_pass(channels, len, cfg, &mut sink, &mut tick)?;
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    (tick.progress)(1.0);

    sink.findings.sort_by_key(|f| (f.start, f.channel));
    Some(Report { findings: sink.findings, truncated: sink.truncated })
}

/// [`scan_with`] over `state` read from its store, one [`StoreChannel`] per channel, with
/// [`Config::new`] at the document's rate. `Ok(None)` when cancelled; an error when a read from
/// the store failed (the scan would have seen silence there).
pub fn scan_doc(state: &DocState, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> io::Result<Option<Report>> {
    let cfg = Config::new(state.sample_rate());
    let sources: Vec<StoreChannel> = (0..state.channel_count()).map(|ch| StoreChannel::new(state, ch)).collect();
    let refs: Vec<&dyn Samples> = sources.iter().map(|s| s as &dyn Samples).collect();
    let report = scan_with(&refs, &cfg, cancel, progress);
    drop(refs);
    if let Some(e) = sources.into_iter().find_map(StoreChannel::into_error) {
        return Err(e);
    }
    Ok(report)
}

/// Progress through the passes after the main loop: 0.5 to 1.0 by frames read, with the cancel
/// flag checked at each step.
pub(super) struct Ticker<'a> {
    cancel: &'a AtomicBool,
    progress: &'a mut dyn FnMut(f64),
    done: u64,
    total: u64,
}

impl Ticker<'_> {
    /// `frames` more of the passes' work is done. `None` when the scan is cancelled (and then
    /// nothing is reported).
    pub(super) fn step(&mut self, frames: u64) -> Option<()> {
        if self.cancel.load(Ordering::Relaxed) {
            return None;
        }
        self.done = self.done.saturating_add(frames).min(self.total);
        let part = if self.total == 0 { 1.0 } else { self.done as f64 / self.total as f64 };
        (self.progress)(0.5 + 0.5 * part);
        Some(())
    }
}

/// Findings kept so far, and whether any were dropped past [`MAX_FINDINGS`].
#[derive(Default)]
pub(super) struct Sink {
    findings: Vec<Finding>,
    truncated: bool,
}

impl Sink {
    pub(super) fn push(&mut self, finding: Finding) {
        if self.findings.len() >= MAX_FINDINGS {
            self.truncated = true;
        } else {
            self.findings.push(finding);
        }
    }
}

/// One channel's open runs, carried from chunk to chunk: clipped (first frame, length, largest
/// magnitude) and over-ceiling (first and last over frame, highest peak).
#[derive(Default)]
struct Carry {
    clip: Option<(u64, u64, f32)>,
    tp: Option<(u64, u64, f32)>,
}

fn clip_finding(channel: usize, start: u64, end: u64, top: f32) -> Finding {
    Finding { kind: Kind::Clipping, severity: Severity::Error, channel: Some(channel), start, end, value: f64::from(top), excess_db: 0.0 }
}

fn true_peak_finding(channel: usize, start: u64, end: u64, top: f32) -> Finding {
    Finding { kind: Kind::TruePeak, severity: Severity::Error, channel: Some(channel), start, end, value: db(f64::from(top)), excess_db: 0.0 }
}

fn dead_air_finding(start: u64, end: u64, top: f32) -> Finding {
    Finding { kind: Kind::DeadAir, severity: Severity::Warning, channel: None, start, end, value: db(f64::from(top)), excess_db: 0.0 }
}

pub(super) fn db(x: f64) -> f64 {
    if x <= 0.0 { f64::NEG_INFINITY } else { 20.0 * x.log10() }
}

/// Fill `out` with `src` from `start`, which may be negative or run past the end. Outside the
/// source the samples are silence.
pub(super) fn read_padded(src: &dyn Samples, start: i64, out: &mut [f32]) {
    out.fill(0.0);
    let lo = start.max(0);
    let hi = (start + out.len() as i64).min(src.len() as i64);
    if hi > lo {
        let at = (lo - start) as usize;
        src.read(lo as usize, &mut out[at..at + (hi - lo) as usize]);
    }
}
