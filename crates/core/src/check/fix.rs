//! The suggested fix for a finding (K4): one [`Fix`] that an existing tool can run on the finding's
//! range and channels. Pure: [`suggest`] reads a [`Finding`] and changes no document. Applying a
//! fix is another step (K4.4).
//!
//! - Loudness drift: Amplify by the opposite of the finding's value, so a stretch 8 LU louder than
//!   the file goes down 8 dB and one 8 LU quieter goes up 8 dB.
//! - Dead air: Delete the range.
//! - Mains hum: Noise Reduction at [`HUM_REDUCE_DB`], no smoothing or decay, 16384-point FFT. The
//!   noise print comes from the quietest 0.5 s of the finding (K4.5), captured when the fix is
//!   applied.
//! - Plosive: High-Pass Filter at [`PLOSIVE_CUTOFF_HZ`] and 24 dB per octave.
//! - DC offset: Remove DC Offset.
//! - Clipping: DeClipper at its default settings (`threshold_db` -0.1, `min_run` 3) on the finding's
//!   range and channels (Q10, Q11: a release build may run it though the tool is otherwise hidden).
//! - True peak: the Dynamics limiter alone (compressor and expander off, limiter on) with
//!   `limit_db` at [`TRUE_PEAK_CEILING_DB`] and [`LIMITER_LOOKAHEAD_MS`] of lookahead. The label is
//!   "Limiter", Audition's word for that section of Dynamics. The limiter delays its audio by the
//!   lookahead, so [`apply`] runs it ahead of the range: the silent first frames are fed from the
//!   range's own start and thrown away, the lookahead frames past the range end are read and not
//!   written, and only the finding's range is replaced, with audio aligned to the original.

use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{Finding, Kind};
use crate::diagnostics::declip;
use crate::doc::DocState;
use crate::doc::edit::{self, Crossfades, Edit, EditError};
use crate::effects::{self, AMPLIFY_MAX_GAIN_DB, MIN_GAIN_DB, Params, RunContext};
use crate::noise;
use crate::settings::DEFAULT_TRUE_PEAK_DBTP;

/// Every channel: the mask of a finding that covers all of them.
pub const ALL_CHANNELS: ChannelMask = u64::MAX;

/// The channels a fix covers, one bit per channel (bit 0 is channel 0). See [`ALL_CHANNELS`].
pub type ChannelMask = u64;

/// Cutoff of the plosive fix, Hz: the band the plosive detector measures ([`super::Config`]'s
/// `plosive_band_hz`).
pub const PLOSIVE_CUTOFF_HZ: f64 = 120.0;

/// The plosive fix's `slope` setting: the index of High-Pass Filter's slope choice, which is 1 for
/// 24 dB per octave (choices `12`, `24`).
pub const PLOSIVE_SLOPE_CHOICE: f64 = 1.0;

/// The hum fix's "Reduce by" setting, dB (the most the effect allows). The print is taken from inside
/// the hum, so the hum lines are cut only as far as the bins around them. The hum detector asks a line
/// to stand out from those bins, so a partial cut (the default 16 dB at 50 % is about 8 dB, 40 dB still
/// left the lines 15 dB over their cut neighbours) leaves the finding in place. At 100 dB both fall
/// to the numeric floor.
pub const HUM_REDUCE_DB: f64 = 100.0;

/// The true-peak fix's ceiling, dB: the default `true_peak_ceiling_dbtp` (`suggest` is pure, so it
/// cannot read the session's setting).
pub const TRUE_PEAK_CEILING_DB: f64 = DEFAULT_TRUE_PEAK_DBTP as f64;

/// The true-peak fix's lookahead, ms (Dynamics allows 0 to 10).
pub const LIMITER_LOOKAHEAD_MS: f64 = 5.0;

/// A fix a finding suggests.
#[derive(Debug, Clone, PartialEq)]
pub struct Fix {
    /// The fix's name, in Audition's words.
    pub label: &'static str,
    /// The frames it covers: the finding's start up to, not including, its end.
    pub range: Range<u64>,
    /// The channels it covers.
    pub channels: ChannelMask,
    /// What it does to them.
    pub operation: Operation,
}

/// What a fix does.
#[derive(Debug, Clone, PartialEq)]
pub enum Operation {
    /// Run the effect with this id (its `Effect::id`). Each setting is keyed by its
    /// `ParamDesc::id` and given in the effect's own units (a choice is its index). A setting left
    /// out takes the effect's default.
    Effect { id: &'static str, settings: Vec<(&'static str, f64)> },
    /// Delete the range.
    Delete,
    /// Run DeClipper with these settings (`declip::Params`).
    DeClip { threshold_db: f64, min_run: u32 },
}

/// The fix for `finding`, or `None` when its range is empty, its channel is past the mask, or its
/// level is outside what the tool accepts.
pub fn suggest(finding: &Finding) -> Option<Fix> {
    if finding.start >= finding.end {
        return None;
    }
    let channels = match finding.channel {
        None => ALL_CHANNELS,
        Some(channel) => channel_bit(channel)?,
    };
    let (label, operation) = match finding.kind {
        Kind::LoudnessDrift => {
            let gain = -finding.value;
            if !(MIN_GAIN_DB..=AMPLIFY_MAX_GAIN_DB).contains(&gain) {
                return None;
            }
            ("Amplify", Operation::Effect { id: "amplify", settings: vec![("left_db", gain), ("right_db", gain)] })
        }
        Kind::DeadAir => ("Delete", Operation::Delete),
        Kind::MainsHum => (
            "Noise Reduction",
            Operation::Effect {
                id: "noise_reduction",
                settings: vec![
                    ("reduce_db", HUM_REDUCE_DB),
                    ("reduction", 100.0),
                    ("smoothing_freq", 0.0),
                    ("smoothing_time", 0.0),
                    ("decay", 0.0),
                    ("fft_size", 5.0),
                ],
            },
        ),
        Kind::Plosive => (
            "High-Pass Filter",
            Operation::Effect { id: "high_pass", settings: vec![("cutoff", PLOSIVE_CUTOFF_HZ), ("slope", PLOSIVE_SLOPE_CHOICE)] },
        ),
        Kind::DcOffset => ("Remove DC Offset", Operation::Effect { id: "dc_offset", settings: Vec::new() }),
        Kind::Clipping => {
            let d = declip::Params::default();
            (declip::LABEL, Operation::DeClip { threshold_db: d.threshold_db, min_run: d.min_run })
        }
        Kind::TruePeak => (
            "Limiter",
            Operation::Effect {
                id: "dynamics",
                settings: vec![
                    ("comp_on", 0.0),
                    ("expand_on", 0.0),
                    ("limit_on", 1.0),
                    ("comp_ratio", 1.0),
                    ("expand_ratio", 1.0),
                    ("limit_db", TRUE_PEAK_CEILING_DB),
                    ("lookahead_ms", LIMITER_LOOKAHEAD_MS),
                ],
            },
        ),
    };
    Some(Fix { label, range: finding.start..finding.end, channels, operation })
}

/// Run `fix` on `doc` as one undoable edit, on the fix's range and channels.
///
/// A Noise Reduction fix (`noise_reduction`) first captures a noise print from the quietest 0.5 s
/// of its range, on its channels, and makes it the session's current print with
/// [`noise::set_current`]. That replaces any earlier print: the print is global state, and undo
/// does not restore it.
pub fn apply(doc: &DocState, fix: &Fix, crossfades: Crossfades, cancel: &AtomicBool) -> Result<Edit, EditError> {
    let channels = edit::ChannelMask::from_bits(fix.channels).within(doc.channel_count());
    match &fix.operation {
        Operation::Delete => edit::delete(doc, fix.range.clone(), channels, crossfades),
        Operation::Effect { id, settings } => {
            let effect = effects::find(id).ok_or_else(|| EditError::Unsupported(format!("no effect {id:?}")))?;
            let descs = effect.parameters();
            let mut params = Params::defaults(effect);
            for &(key, value) in settings {
                let i = descs
                    .iter()
                    .position(|p| p.id == key)
                    .ok_or_else(|| EditError::Unsupported(format!("{} has no setting {key:?}", effect.name())))?;
                params[i] = value;
            }
            effects::validate(effect, &params).map_err(EditError::Unsupported)?;
            if *id == "noise_reduction" {
                capture_print_for(doc, fix, cancel)?;
            }
            let delay =
                descs.iter().position(|p| p.id == "lookahead_ms").map_or(0, |i| (params[i] * f64::from(doc.sample_rate()) / 1000.0).round() as u64);
            if delay > 0 {
                return apply_with_lookahead(effect, &params, doc, fix.range.clone(), channels, crossfades, cancel, delay);
            }
            effects::apply(effect, &params, doc, fix.range.clone(), channels, crossfades, cancel)
        }
        Operation::DeClip { threshold_db, min_run } => {
            let params = declip::Params { threshold_db: *threshold_db, min_run: *min_run };
            params.validate().map_err(EditError::Unsupported)?;
            Ok(declip::declip(doc, fix.range.clone(), channels, &params, crossfades, cancel)?.edit)
        }
    }
}

/// Run a stateful `effect` that delays its audio by `delay` frames, so the range comes out aligned.
/// The edit covers exactly `range`; `delay` frames before the run's output starts are fed from the
/// range start and their (silent) output dropped, and the `delay` frames past the range end are read
/// from the document (zeros past its end) and their output lost. Nothing outside `range` changes.
#[allow(clippy::too_many_arguments)]
fn apply_with_lookahead(
    effect: &dyn effects::Effect,
    params: &[f64],
    doc: &DocState,
    range: Range<u64>,
    channels: edit::ChannelMask,
    crossfades: Crossfades,
    cancel: &AtomicBool,
    delay: u64,
) -> Result<Edit, EditError> {
    let active = channels.active(doc.channel_count());
    let ctx = RunContext { doc, range: range.clone(), channels: active.clone(), sample_rate: doc.sample_rate() };
    let mut run = effect
        .begin(params, &ctx)
        .map_err(EditError::Io)?
        .ok_or_else(|| EditError::Unsupported(format!("{} keeps no state to align", effect.name())))?;
    let len = doc.len_frames();
    let mut fed = range.start;
    let mut feed = |n: usize, out: &mut [&mut [f32]]| -> std::io::Result<()> {
        let mut input = vec![vec![0.0f32; n]; active.len()];
        for (buf, &c) in input.iter_mut().zip(&active) {
            if fed < len {
                let want = (len - fed).min(n as u64) as usize;
                doc.read(c, fed, &mut buf[..want]).map_err(|e| std::io::Error::other(format!("{e:?}")))?;
            }
        }
        let ins: Vec<&[f32]> = input.iter().map(Vec::as_slice).collect();
        run.process(fed.min(len.saturating_sub(1)), &ins, out)?;
        fed += n as u64;
        Ok(())
    };
    let n = delay as usize;
    let mut sink = vec![vec![0.0f32; n]; active.len()];
    let mut sinks: Vec<&mut [f32]> = sink.iter_mut().map(Vec::as_mut_slice).collect();
    let mut warmed = false;
    edit::replace_range(doc, range.clone(), channels, effect.name(), crossfades, cancel, |_, input, output| {
        if !warmed {
            feed(n, &mut sinks)?;
            warmed = true;
        }
        let _ = input;
        feed(output.first().map_or(0, |o| o.len()), output)
    })
}

/// Frames read per call while scanning for the quietest window: keeps the read buffer small.
const SCAN_CHUNK_FRAMES: usize = 4096;

/// Capture the noise print of a Noise Reduction fix from the quietest 0.5 s of its range and make
/// it the current print. A capture error (a window too short to analyse) is
/// [`EditError::Unsupported`].
fn capture_print_for(doc: &DocState, fix: &Fix, cancel: &AtomicBool) -> Result<(), EditError> {
    let window = quietest_window(doc, fix.range.clone(), fix.channels, cancel)?;
    if cancel.load(Ordering::Relaxed) {
        return Err(EditError::Cancelled);
    }
    let print = noise::capture(doc, window).map_err(EditError::Unsupported)?;
    noise::set_current(print);
    Ok(())
}

/// The quietest stretch of `range` on the channels in `channels` (bit per channel): a window of
/// half the sample rate in frames, stepped by a quarter window, with the lowest RMS over all the
/// channels. Reads through the store in small chunks, so the range is never held in RAM. A range
/// no longer than the window, or one with no channels in the document, gives the whole range.
/// `cancel` is checked before each window.
fn quietest_window(doc: &DocState, range: Range<u64>, channels: ChannelMask, cancel: &AtomicBool) -> Result<Range<u64>, EditError> {
    let len = doc.len_frames();
    if range.start > range.end || range.end > len {
        return Err(EditError::OutOfRange { range, len });
    }
    let window = (u64::from(doc.sample_rate()) / 2).max(1);
    if range.end - range.start <= window {
        return Ok(range);
    }
    let hop = (window / 4).max(1);
    let active = edit::ChannelMask::from_bits(channels).within(doc.channel_count()).active(doc.channel_count());
    if active.is_empty() {
        return Ok(range);
    }
    let mut buf = vec![0.0f32; SCAN_CHUNK_FRAMES];
    let mut quietest: Option<(f64, u64)> = None;
    let mut start = range.start;
    while start + window <= range.end {
        if cancel.load(Ordering::Relaxed) {
            return Err(EditError::Cancelled);
        }
        let stop = start + window;
        let mut sum = 0.0f64;
        for &c in &active {
            let mut at = start;
            while at < stop {
                let want = (stop - at).min(SCAN_CHUNK_FRAMES as u64) as usize;
                let got = doc.read(c, at, &mut buf[..want])?;
                if got == 0 {
                    return Err(EditError::OutOfRange { range, len });
                }
                sum += buf[..got].iter().map(|&x| f64::from(x) * f64::from(x)).sum::<f64>();
                at += got as u64;
            }
        }
        let rms = (sum / (window as f64 * active.len() as f64)).sqrt();
        if rms.is_finite() && quietest.is_none_or(|(best, _)| rms < best) {
            quietest = Some((rms, start));
        }
        start += hop;
    }
    let first = range.start;
    let at = quietest.map_or(first, |(_, at)| at);
    Ok(at..at + window)
}

/// The mask with only `channel`'s bit set; `None` past the 64 channels a mask holds.
fn channel_bit(channel: usize) -> Option<ChannelMask> {
    u32::try_from(channel).ok().and_then(|shift| 1u64.checked_shl(shift))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::Severity;
    use crate::effects::{Effect, HighPass};

    fn finding(kind: Kind, channel: Option<usize>, start: u64, end: u64, value: f64) -> Finding {
        Finding { kind, severity: Severity::Warning, channel, start, end, value }
    }

    fn operation_of(finding: &Finding) -> Option<Operation> {
        suggest(finding).map(|fix| fix.operation)
    }

    fn effect(id: &'static str, settings: Vec<(&'static str, f64)>) -> Option<Operation> {
        Some(Operation::Effect { id, settings })
    }

    #[test]
    fn every_named_kind_has_one_fix() {
        let drift_up = finding(Kind::LoudnessDrift, None, 0, 480_000, 8.0);
        assert_eq!(operation_of(&drift_up), effect("amplify", vec![("left_db", -8.0), ("right_db", -8.0)]));
        assert_eq!(suggest(&drift_up).map(|f| (f.label, f.channels)), Some(("Amplify", ALL_CHANNELS)));

        let drift_down = finding(Kind::LoudnessDrift, None, 0, 480_000, -8.0);
        assert_eq!(operation_of(&drift_down), effect("amplify", vec![("left_db", 8.0), ("right_db", 8.0)]));

        let dead_air = finding(Kind::DeadAir, None, 768_000, 936_000, -70.0);
        let fix = suggest(&dead_air);
        assert_eq!(fix.as_ref().map(|f| f.range.clone()), Some(768_000..936_000));
        assert_eq!(fix.map(|f| f.operation), Some(Operation::Delete));

        let hum = finding(Kind::MainsHum, Some(1), 0, 480_000, 60.0);
        assert_eq!(
            operation_of(&hum),
            effect(
                "noise_reduction",
                vec![
                    ("reduce_db", HUM_REDUCE_DB),
                    ("reduction", 100.0),
                    ("smoothing_freq", 0.0),
                    ("smoothing_time", 0.0),
                    ("decay", 0.0),
                    ("fft_size", 5.0)
                ]
            )
        );
        assert_eq!(suggest(&hum).map(|f| f.channels), Some(0b10));

        let plosive = finding(Kind::Plosive, Some(0), 48_000, 96_000, -20.0);
        assert_eq!(operation_of(&plosive), effect("high_pass", vec![("cutoff", 120.0), ("slope", 1.0)]));
        // Slope choice 1 is the second of High-Pass Filter's choices: 24 dB per octave.
        let slope_desc = HighPass.parameters().iter().find(|p| p.id == "slope");
        assert_eq!(slope_desc.and_then(|p| p.choices.get(1).copied()), Some("24"));
        assert_eq!(suggest(&plosive).map(|f| f.channels), Some(0b1));

        let dc = finding(Kind::DcOffset, Some(0), 0, 480_000, 0.03);
        assert_eq!(operation_of(&dc), effect("dc_offset", Vec::new()));

        let clipping = finding(Kind::Clipping, Some(0), 0, 480_000, 1.0);
        assert_eq!(operation_of(&clipping), Some(Operation::DeClip { threshold_db: -0.1, min_run: 3 }));
        assert_eq!(suggest(&clipping).map(|f| (f.label, f.channels)), Some(("DeClipper", 0b1)));

        let over = finding(Kind::TruePeak, Some(1), 0, 480_000, 0.5);
        assert_eq!(
            operation_of(&over),
            effect(
                "dynamics",
                vec![
                    ("comp_on", 0.0),
                    ("expand_on", 0.0),
                    ("limit_on", 1.0),
                    ("comp_ratio", 1.0),
                    ("expand_ratio", 1.0),
                    ("limit_db", -1.0),
                    ("lookahead_ms", 5.0)
                ]
            )
        );
        assert_eq!(suggest(&over).map(|f| (f.label, f.channels)), Some(("Limiter", 0b10)));
    }

    #[test]
    fn quietest_window_finds_the_quiet_half_second_and_short_ranges_give_the_whole_range() {
        use crate::doc::{Channel, DocState, Piece, SourceFormat};
        use crate::store::{BLOCK_FRAMES, Store, StoreOptions};
        use std::sync::atomic::AtomicBool;

        const RATE: u32 = 48_000;
        let dir = std::env::temp_dir().join(format!("wavcraft-fix-quietest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::create_with(&dir, StoreOptions { cache_bytes: 16 << 20, ..StoreOptions::default() }).unwrap();

        // 3 s loud (0.5), a quiet 0.5 s at 1.25 s to 1.75 s (0.01), then loud again.
        let quiet = (RATE as usize * 5 / 4)..(RATE as usize * 7 / 4);
        let data: Vec<f32> = (0..3 * RATE as usize).map(|n| if quiet.contains(&n) { 0.01 } else { 0.5 }).collect();
        let chan = Channel::from_pieces(data.chunks(BLOCK_FRAMES).map(|b| Piece::whole(store.append(b).unwrap()).unwrap()));
        let doc = DocState::new(store.clone(), vec![chan], RATE, SourceFormat::synthetic(RATE, 1)).unwrap();

        let cancel = AtomicBool::new(false);
        let window = quietest_window(&doc, 0..3 * u64::from(RATE), 0b1, &cancel).unwrap();
        assert_eq!(window.end - window.start, u64::from(RATE / 2));
        let quiet_start = quiet.start as u64;
        let quiet_end = quiet.end as u64;
        assert!(window.start < quiet_end && window.end > quiet_start, "window {window:?} misses the quiet stretch");

        let short = quietest_window(&doc, 10..10 + u64::from(RATE / 4), 0b1, &cancel).unwrap();
        assert_eq!(short, 10..10 + u64::from(RATE / 4));

        drop(doc);
        drop(store);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_fix_for_an_empty_range_a_gain_out_of_reach_or_a_channel_past_the_mask() {
        assert_eq!(suggest(&finding(Kind::DeadAir, None, 100, 100, -70.0)), None);
        assert_eq!(suggest(&finding(Kind::LoudnessDrift, None, 0, 480_000, -45.0)), None);
        assert_eq!(suggest(&finding(Kind::LoudnessDrift, None, 0, 480_000, f64::NAN)), None);
        assert_eq!(suggest(&finding(Kind::DcOffset, Some(64), 0, 480_000, 0.03)), None);
        assert_eq!(suggest(&finding(Kind::DcOffset, Some(63), 0, 480_000, 0.03)).map(|f| f.channels), Some(1u64 << 63));
    }
}
