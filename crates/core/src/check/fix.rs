//! The suggested fix for a finding (K4): one [`Fix`] that an existing tool can run on the finding's
//! range and channels. Pure: [`suggest`] reads a [`Finding`] and changes no document. Applying a
//! fix is another step (K4.4).
//!
//! - Loudness drift: Amplify by the opposite of the finding's value, so a stretch 8 LU louder than
//!   the file goes down 8 dB and one 8 LU quieter goes up 8 dB.
//! - Dead air: Delete the range.
//! - Mains hum: Noise Reduction with its default settings (K4.5 captures the noise print first).
//! - Plosive: High-Pass Filter at [`PLOSIVE_CUTOFF_HZ`] and 24 dB per octave.
//! - DC offset: Remove DC Offset.
//! - Clipping: DeClipper at its default settings (`threshold_db` -0.1, `min_run` 3) on the finding's
//!   range and channels (Q10, Q11: a release build may offer and run it). A run longer than
//!   [`declip::MAX_REPAIR_RUN`] frames is a held level, not a clipped peak, and DeClipper leaves it
//!   alone: [`apply`] then returns an edit for which [`Edit::is_noop`] is true. That is how a
//!   caller learns "not fixable"; it must not push such an edit as a History step.
//! - True peak: the Dynamics limiter alone (compressor and expander off, limiter on) with
//!   `limit_db` at [`TRUE_PEAK_CEILING_DB`] minus the finding's largest local intersample excess
//!   (`Finding::excess_db`) minus [`TRUE_PEAK_MARGIN_DB`], so the limiter's sample ceiling puts the
//!   true peak at or under the ceiling. `None` when that `limit_db` is outside the effect's range or
//!   not finite. Label "Limiter", Audition's word for that section of Dynamics. Two pads widen the
//!   range, each added in one place: [`suggest`] pads the finding's range by
//!   [`TRUE_PEAK_SUPPORT_FRAMES`] on each side (the interpolator reads that many neighbours, so they
//!   shape the peak too); [`apply`] then pads that by the crossfade edge length (+1 frame), because
//!   `replace_range` crossfades the first and last edge frames of the written range with the old
//!   audio and `suggest` does not know the `Crossfades`; the result is clamped to the document. So
//!   the finding and its support frames get full weight. The limiter delays its audio by its
//!   lookahead ([`LIMITER_LOOKAHEAD_MS`]); [`apply`] feeds it ahead of the range and writes back
//!   only the (padded) range, aligned to the original (see `apply_with_lookahead`): the lookahead
//!   does not change the written range.
//!
//! Order: the declip comes before the true-peak fix. A clipped plateau is also a true-peak over, and
//! DeClipper redraws it (often higher, as the real peak); limiting first would flatten the plateau
//! further and DeClipper would then find no clipped run to redraw. After the declip, rescan: the
//! true-peak findings left are the ones to fix.

use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{Finding, Kind};
use crate::diagnostics::declip;
use crate::doc::DocState;
use crate::doc::edit::{self, Crossfades, Edit, EditError};
use crate::effects::{self, AMPLIFY_MAX_GAIN_DB, MIN_GAIN_DB, Params, RunContext};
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

/// The true-peak fix's ceiling, dBTP: the default `true_peak_ceiling_dbtp` (`suggest` is pure, so it
/// cannot read the session's setting).
pub const TRUE_PEAK_CEILING_DB: f64 = DEFAULT_TRUE_PEAK_DBTP as f64;

/// The true-peak fix's lookahead, ms (Dynamics allows 0 to 10).
pub const LIMITER_LOOKAHEAD_MS: f64 = 5.0;

/// Safety margin under the ceiling, dB, subtracted from the true-peak fix's `limit_db`: the
/// excess (`Finding::excess_db`) is measured on the input, and the limiter's gain moves it by a
/// little, and a tone that starts or ends abruptly makes the interpolator overshoot at its
/// edges (measured on the planted tone: 0.1 to 0.15 dB over the ceiling at 0.1 dB of margin, clean
/// at 0.3 dB). So the true peak after one fix lands under the ceiling only with this margin.
pub const TRUE_PEAK_MARGIN_DB: f64 = 0.3;

/// Input frames the true-peak interpolator reads on each side of a sample, so the frames the
/// true-peak fix pads its range by. soundcraft's `LoudnessMeter` (the meter `loudness::measure`
/// and a finding's `value` use) is a 12-tap FIR (`TP_TAPS` in soundcraft-dsp's `meter.rs`, private
/// to it), and one sample reaches 11 later outputs; the scan's own detector reads 8 on each side
/// (`HALF_TAPS`). The larger, 12, covers both.
pub const TRUE_PEAK_SUPPORT_FRAMES: u64 = 12;

/// The range of the Dynamics `limit_db` setting, dB.
const LIMIT_DB_RANGE: std::ops::RangeInclusive<f64> = -60.0..=0.0;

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
/// level is outside what the tool accepts. Pure: it reads only the finding.
///
/// Apply a Clipping fix before a True peak one, then rescan: see the module doc. A True peak fix's
/// range is the finding's padded by [`TRUE_PEAK_SUPPORT_FRAMES`] each side; [`apply`] pads it more by
/// the crossfade edge and clamps it to the document, because `suggest` knows neither.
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
        Kind::MainsHum => ("Noise Reduction", Operation::Effect { id: "noise_reduction", settings: Vec::new() }),
        Kind::Plosive => (
            "High-Pass Filter",
            Operation::Effect { id: "high_pass", settings: vec![("cutoff", PLOSIVE_CUTOFF_HZ), ("slope", PLOSIVE_SLOPE_CHOICE)] },
        ),
        Kind::DcOffset => ("Remove DC Offset", Operation::Effect { id: "dc_offset", settings: Vec::new() }),
        Kind::Clipping => {
            let d = declip::Params::default();
            (declip::LABEL, Operation::DeClip { threshold_db: d.threshold_db, min_run: d.min_run })
        }
        Kind::TruePeak => {
            let limit_db = TRUE_PEAK_CEILING_DB - finding.excess_db - TRUE_PEAK_MARGIN_DB;
            if !limit_db.is_finite() || !LIMIT_DB_RANGE.contains(&limit_db) {
                return None;
            }
            (
                "Limiter",
                Operation::Effect {
                    id: "dynamics",
                    settings: vec![
                        ("comp_on", 0.0),
                        ("expand_on", 0.0),
                        ("limit_on", 1.0),
                        ("comp_ratio", 1.0),
                        ("expand_ratio", 1.0),
                        ("limit_db", limit_db),
                        ("lookahead_ms", LIMITER_LOOKAHEAD_MS),
                    ],
                },
            )
        }
    };
    let range = if finding.kind == Kind::TruePeak {
        finding.start.saturating_sub(TRUE_PEAK_SUPPORT_FRAMES)..finding.end.saturating_add(TRUE_PEAK_SUPPORT_FRAMES)
    } else {
        finding.start..finding.end
    };
    Some(Fix { label, range, channels, operation })
}

/// Run `fix` on `doc` as one undoable edit, on the fix's range and channels. The edit keeps the
/// document's length and changes no frame outside the fix's range (clamped to the document; the
/// limiter fix also widens it by the crossfade edge, see the module doc). A fix whose range is empty
/// once clamped (past the end, or reversed) is a stale finding: every operation refuses it with
/// [`EditError::Unsupported`] and changes nothing (DeClipper would take an empty range as the whole
/// file). A Clipping fix on a held level (a run past DeClipper's repair limit) gives an edit with
/// [`Edit::is_noop`] true: not fixable.
pub fn apply(doc: &DocState, fix: &Fix, crossfades: Crossfades, cancel: &AtomicBool) -> Result<Edit, EditError> {
    apply_with_progress(doc, fix, crossfades, cancel, &mut |_| {})
}

/// [`apply`] that reports progress (0.0 to 1.0) to `progress`. The progress is staged, not
/// per-frame: neither `edit::delete` nor `effects::apply` exposes a hook, so it is 0.0 at the
/// start, 0.5 once the fix is resolved and checked (the work starts), and 1.0 when it is done.
///
/// `cancel` is checked before the work and, for a Delete (which cannot be stopped part way, and
/// whose signature has no flag), again after it: a set flag gives [`EditError::Cancelled`] and the
/// edit is dropped, so no History step is made. An effect and DeClipper check the flag themselves.
pub fn apply_with_progress(
    doc: &DocState,
    fix: &Fix,
    crossfades: Crossfades,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64),
) -> Result<Edit, EditError> {
    progress(0.0);
    if cancel.load(Ordering::Relaxed) {
        return Err(EditError::Cancelled);
    }
    let clamped = fix.range.start.min(doc.len_frames())..fix.range.end.min(doc.len_frames());
    if clamped.is_empty() {
        return Err(EditError::Unsupported("the finding is outside the document: scan again".into()));
    }
    let fix = &Fix { range: clamped, ..fix.clone() };
    let channels = edit::ChannelMask::from_bits(fix.channels).within(doc.channel_count());
    let edit = match &fix.operation {
        Operation::Delete => {
            progress(0.5);
            let edit = edit::delete(doc, fix.range.clone(), channels, crossfades)?;
            if cancel.load(Ordering::Relaxed) {
                return Err(EditError::Cancelled);
            }
            edit
        }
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
            let delay =
                descs.iter().position(|p| p.id == "lookahead_ms").map_or(0, |i| (params[i] * f64::from(doc.sample_rate()) / 1000.0).round() as u64);
            progress(0.5);
            if delay > 0 {
                // The limiter: pad by the edge crossfade (+1, as DeClip's `write_fixes` does) so the
                // finding and its support frames are past the fade-in and before the fade-out.
                let edge = Crossfades::frames(crossfades.edge, doc.sample_rate()).saturating_add(1);
                let range = fix.range.start.saturating_sub(edge)..fix.range.end.saturating_add(edge).min(doc.len_frames());
                apply_with_lookahead(effect, &params, doc, range, channels, crossfades, cancel, delay)?
            } else {
                effects::apply(effect, &params, doc, fix.range.clone(), channels, crossfades, cancel)?
            }
        }
        Operation::DeClip { threshold_db, min_run } => {
            let params = declip::Params { threshold_db: *threshold_db, min_run: *min_run };
            params.validate().map_err(EditError::Unsupported)?;
            progress(0.5);
            declip::declip(doc, fix.range.clone(), channels, &params, crossfades, cancel)?.edit
        }
    };
    progress(1.0);
    Ok(edit)
}

/// Run a stateful `effect` that delays its audio by `delay` frames, so the range comes out aligned.
/// The edit covers exactly `range`: the first `delay` frames of output (silence) are dropped after
/// feeding the effect from the range start, and the `delay` frames past the range end are read from
/// the document (zeros past its end) so the range's last frames get their lookahead; their output is
/// not written. Nothing outside `range` changes and the length is unchanged.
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
    let mut warmed = false;
    edit::replace_range(doc, range.clone(), channels, effect.name(), crossfades, cancel, |_, _, output| {
        if !warmed {
            let mut sinks: Vec<&mut [f32]> = sink.iter_mut().map(Vec::as_mut_slice).collect();
            feed(n, &mut sinks)?;
            warmed = true;
        }
        feed(output.first().map_or(0, |o| o.len()), output)
    })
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
        Finding { kind, severity: Severity::Warning, channel, start, end, value, excess_db: 0.0 }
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
        assert_eq!(operation_of(&hum), effect("noise_reduction", Vec::new()));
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

        // Intersample excess 2.9 dB (-0.5 over a sample peak of -3.4): the limiter goes that far
        // below the -1 dBTP ceiling.
        let over = Finding { excess_db: 2.9, ..finding(Kind::TruePeak, Some(1), 0, 480_000, -0.5) };
        let limit_db: f64 = -1.0 - 2.9 - 0.3;
        assert!((limit_db + 4.2).abs() < 1e-9);
        assert_eq!(suggest(&over).map(|f| f.range), Some(0..480_012));
        let mid = Finding { excess_db: 2.9, ..finding(Kind::TruePeak, Some(1), 100, 101, -0.5) };
        assert_eq!(suggest(&mid).map(|f| f.range), Some(88..113));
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
                    ("limit_db", limit_db),
                    ("lookahead_ms", 5.0)
                ]
            )
        );
        assert_eq!(suggest(&over).map(|f| (f.label, f.channels)), Some(("Limiter", 0b10)));
    }

    #[test]
    fn the_support_constant_covers_the_scan_interpolator() {
        // soundcraft's meter (12 taps) is private; the scan's own interpolator is `HALF_TAPS`.
        assert_eq!(TRUE_PEAK_SUPPORT_FRAMES, 12);
        assert!(TRUE_PEAK_SUPPORT_FRAMES >= crate::check::HALF_TAPS as u64);
    }

    #[test]
    fn no_true_peak_fix_when_the_limit_is_out_of_reach() {
        let tp = |excess_db: f64| Finding { excess_db, ..finding(Kind::TruePeak, Some(0), 0, 480_000, -0.5) };
        // Excess 70 dB: limit_db would be -71.3, below -60.
        assert_eq!(suggest(&tp(70.0)), None);
        // Negative excess: limit_db above 0.
        assert_eq!(suggest(&tp(-10.0)), None);
        assert_eq!(suggest(&tp(f64::NAN)), None);
        assert_eq!(suggest(&tp(f64::INFINITY)), None);
        assert!(suggest(&tp(0.0)).is_some());
    }

    #[test]
    fn no_fix_for_an_empty_range_a_gain_out_of_reach_or_a_channel_past_the_mask() {
        assert_eq!(suggest(&finding(Kind::DeadAir, None, 100, 100, -70.0)), None);
        assert_eq!(suggest(&finding(Kind::LoudnessDrift, None, 0, 480_000, -45.0)), None);
        assert_eq!(suggest(&finding(Kind::LoudnessDrift, None, 0, 480_000, f64::NAN)), None);
        assert_eq!(suggest(&finding(Kind::DcOffset, Some(64), 0, 480_000, 0.03)), None);
        assert_eq!(suggest(&finding(Kind::DcOffset, Some(63), 0, 480_000, 0.03)).map(|f| f.channels), Some(1u64 << 63));
    }

    fn doc(name: &str, frames: usize) -> DocState {
        use crate::doc::{Channel, Piece, SourceFormat};
        use crate::store::{Store, StoreOptions};
        let dir = std::env::temp_dir().join(format!("wavcraft-fix-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::create_with(&dir, StoreOptions::default()).unwrap();
        let data = vec![0.25f32; frames];
        let ch = Channel::from_pieces([Piece::whole(store.append(&data).unwrap()).unwrap()]);
        DocState::new(store, vec![ch], 48_000, SourceFormat::synthetic(48_000, 1)).unwrap()
    }

    fn fix_of(operation: Operation) -> Fix {
        Fix { label: "Test", range: 1000..2000, channels: ALL_CHANNELS, operation }
    }

    #[test]
    fn a_cancel_flag_already_set_stops_a_delete_and_an_effect_fix() {
        let d = doc("cancel", 4800);
        let cancel = AtomicBool::new(true);
        let xf = Crossfades::default();
        let delete = fix_of(Operation::Delete);
        assert!(matches!(apply(&d, &delete, xf, &cancel), Err(EditError::Cancelled)));
        let dc = fix_of(Operation::Effect { id: "dc_offset", settings: Vec::new() });
        assert!(matches!(apply(&d, &dc, xf, &cancel), Err(EditError::Cancelled)));
        assert_eq!(d.len_frames(), 4800);
    }

    #[test]
    fn progress_rises_to_one_for_a_delete_and_an_effect() {
        let d = doc("progress", 4800);
        let cancel = AtomicBool::new(false);
        for operation in [Operation::Delete, Operation::Effect { id: "dc_offset", settings: Vec::new() }] {
            let mut seen = Vec::new();
            let edit = apply_with_progress(&d, &fix_of(operation), Crossfades::default(), &cancel, &mut |p| seen.push(p));
            assert!(edit.is_ok());
            assert_eq!(seen.first(), Some(&0.0));
            assert_eq!(seen.last(), Some(&1.0));
            assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
            assert!(seen.iter().any(|&p| p > 0.0 && p < 1.0), "{seen:?}");
        }
    }
}
