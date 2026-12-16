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
//! - Clipping and true peak: no fix yet (K4.6 adds them), so [`suggest`] gives `None`.

use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{Finding, Kind};
use crate::doc::DocState;
use crate::doc::edit::{self, Crossfades, Edit, EditError};
use crate::effects::{self, AMPLIFY_MAX_GAIN_DB, MIN_GAIN_DB, Params};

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
}

/// The fix for `finding`, or `None` when no existing tool answers it (clipping, true peak), when
/// its range is empty, or when its level is outside what the tool accepts.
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
        Kind::Clipping | Kind::TruePeak => return None,
    };
    Some(Fix { label, range: finding.start..finding.end, channels, operation })
}

/// Run `fix` on `doc` as one undoable edit, on the fix's range and channels. See
/// [`apply_with_progress`], which this is without a progress callback.
pub fn apply(doc: &DocState, fix: &Fix, crossfades: Crossfades, cancel: &AtomicBool) -> Result<Edit, EditError> {
    apply_with_progress(doc, fix, crossfades, cancel, &mut |_| {})
}

/// [`apply`] that reports progress (0.0 to 1.0) to `progress`. The progress is staged, not
/// per-frame: neither `edit::delete` nor `effects::apply` exposes a hook, so it is 0.0 at the
/// start, 0.5 once the fix is resolved and checked (the work starts), and 1.0 when it is done.
///
/// `cancel` is checked before the work and, for a Delete (which cannot be stopped part way, and
/// whose signature has no flag), again after it: a set flag gives [`EditError::Cancelled`] and the
/// edit is dropped, so no History step is made. An effect checks the flag between chunks itself.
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
            progress(0.5);
            effects::apply(effect, &params, doc, fix.range.clone(), channels, crossfades, cancel)?
        }
    };
    progress(1.0);
    Ok(edit)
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
        assert_eq!(suggest(&clipping), None);
        assert_eq!(operation_of(&finding(Kind::TruePeak, Some(0), 0, 480_000, 0.5)), None);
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
