use super::types::{
    ALL_CHANNELS, ChannelMask, Fix, LIMITER_LOOKAHEAD_MS, Operation, PLOSIVE_CUTOFF_HZ, PLOSIVE_SLOPE_CHOICE, TRUE_PEAK_CEILING_DB,
    TRUE_PEAK_MARGIN_DB, TRUE_PEAK_SUPPORT_FRAMES,
};
use crate::check::{Finding, Kind};
use crate::diagnostics::declip;
use crate::effects::{AMPLIFY_MAX_GAIN_DB, MIN_GAIN_DB};

/// The range of the Dynamics `limit_db` setting, dB.
const LIMIT_DB_RANGE: std::ops::RangeInclusive<f64> = -60.0..=0.0;

/// The fix for `finding`, or `None` when its range is empty, its channel is past the mask, or its
/// level is outside what the tool accepts. Pure: it reads only the finding.
///
/// Apply a Clipping fix before a True peak one, then rescan: see the module doc. A True peak fix's
/// range is the finding's padded by [`TRUE_PEAK_SUPPORT_FRAMES`] each side; [`apply`] pads it more by
/// the crossfade edge and clamps it to the document, because `suggest` knows neither.
///
/// [`apply`]: super::apply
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
        Kind::MainsHum => {
            // Mains hum sits in 40 to 70 Hz (50 or 60 Hz grids); outside that range is not mains hum.
            if !(40.0..=70.0).contains(&finding.value) {
                return None;
            }
            (
                "DeHummer",
                Operation::Effect {
                    id: "dehummer",
                    settings: vec![
                        ("frequency", finding.value),
                        ("q", 30.0),
                        ("gain_db", -40.0),
                        ("harmonics", 5.0),
                        ("slope", 0.0),
                        ("hum_only", 0.0),
                    ],
                },
            )
        }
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

/// The mask with only `channel`'s bit set; `None` past the 64 channels a mask holds.
fn channel_bit(channel: usize) -> Option<ChannelMask> {
    u32::try_from(channel).ok().and_then(|shift| 1u64.checked_shl(shift))
}
