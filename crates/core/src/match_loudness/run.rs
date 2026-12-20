//! Iterative loudness matching runner and document gain/limiting application.

use std::sync::atomic::AtomicBool;

use crate::doc::DocState;
use crate::doc::edit::{ChannelMask, Crossfades, Edit, EditError, replace_range};
use crate::loudness::{self, Loudness};

use super::limiter::Limiter;
use super::plan::{MatchError, MatchResult, plan};
use super::target::{MAX_PASSES, MatchTo, SETTLE_LU, Target};

const LABEL: &str = "Match Loudness";

/// Match the whole of `doc` to `target`. `before` is a measurement already taken (a Scan); `None`
/// measures here. `progress` gets the fraction of the current pass; `cancel` stops it.
pub fn run(
    doc: &DocState,
    target: &Target,
    before: Option<Loudness>,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64),
) -> Result<MatchResult, MatchError> {
    let len = doc.len_frames();
    let before = match before {
        Some(m) => m,
        None => loudness::measure(doc, 0..len, cancel, progress)?,
    };
    let Some(p) = plan(&before, target) else { return Err(MatchError::NoLoudness) };
    let goal = target.goal_lufs();
    if target.match_to == MatchTo::TruePeak {
        if (before.true_peak_dbtp - target.max_true_peak_dbtp).abs() <= 0.05 {
            let message = format!("True peak already at {:.1} dBTP: nothing changed", target.max_true_peak_dbtp);
            return Ok(unchanged(doc, before, message));
        }
    } else {
        let within = (before.integrated_lufs - goal).abs() <= target.tolerance_lu;
        let tp_ok = !before.true_peak_dbtp.is_finite() || before.true_peak_dbtp <= target.max_true_peak_dbtp;
        if within && tp_ok {
            let message = format!("Already within {:.1} LU of {:.1} LUFS: nothing changed", target.tolerance_lu, goal);
            return Ok(unchanged(doc, before, message));
        }
    }
    let mut gain_db = p.gain_db;
    let mut done: Option<(Edit, Loudness, f64)> = None;
    for pass in 0..MAX_PASSES {
        let edit = apply(doc, gain_db, p.limiter.then_some(target), cancel, progress)?;
        let after = loudness::measure(&edit.state, 0..len, cancel, &mut |_| {})?;
        let short = goal - after.integrated_lufs;
        let settled = !p.limiter || short.abs() <= SETTLE_LU || !after.integrated_lufs.is_finite();
        done = Some((edit, after, gain_db));
        if settled || pass + 1 == MAX_PASSES {
            break;
        }
        gain_db += short;
    }
    let Some((edit, after, gain_db)) = done else { return Err(MatchError::NoLoudness) };
    if target.match_to == MatchTo::TruePeak {
        let on_target = (after.true_peak_dbtp - target.max_true_peak_dbtp).abs() <= 0.1;
        let message = format!("Match Loudness: {:+.2} dB; true peak {:.1} dBTP -> {:.1} dBTP", gain_db, before.true_peak_dbtp, after.true_peak_dbtp);
        return Ok(MatchResult { edit, before, after, gain_db, limited: false, on_target, message });
    }
    let on_target = (after.integrated_lufs - goal).abs() <= target.tolerance_lu;
    let message = format!(
        "Match Loudness: {:+.2} dB{}; {:.1} LUFS -> {:.1} LUFS, true peak {:.1} dBTP{}",
        gain_db,
        if p.limiter { " with limiting" } else { "" },
        before.integrated_lufs,
        after.integrated_lufs,
        after.true_peak_dbtp,
        if p.capped { format!(" (limited by the {:.1} dBTP ceiling; limiting is off)", target.max_true_peak_dbtp) } else { String::new() }
    );
    Ok(MatchResult { edit, before, after, gain_db, limited: p.limiter, on_target, message })
}

/// The no-op result: the file is left as it is, and `before` is what it measured.
fn unchanged(doc: &DocState, before: Loudness, message: String) -> MatchResult {
    MatchResult {
        edit: Edit { state: doc.clone(), label: LABEL.to_string(), change: crate::doc::edit::Change::None, shifts: Vec::new() },
        before,
        after: before,
        gain_db: 0.0,
        limited: false,
        on_target: true,
        message,
    }
}

/// The audio times `gain_db`, through the limiter when `limit` is given. One edit.
pub fn apply(doc: &DocState, gain_db: f64, limit: Option<&Target>, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> Result<Edit, EditError> {
    let len = doc.len_frames().max(1);
    let pre = 10f64.powf(gain_db / 20.0) as f32;
    let mut limiter = limit.map(|t| Limiter::new(doc, t, pre));
    replace_range(doc, 0..doc.len_frames(), ChannelMask::ALL, LABEL, Crossfades::NONE, cancel, |at, ins, outs| {
        progress(at as f64 / len as f64);
        match &mut limiter {
            None => {
                for (o, i) in outs.iter_mut().zip(ins) {
                    for (o, i) in o.iter_mut().zip(*i) {
                        *o = *i * pre;
                    }
                }
            }
            Some(l) => {
                let gains = l.gains(doc, at, ins.first().map_or(0, |c| c.len()))?;
                for (o, i) in outs.iter_mut().zip(ins) {
                    for ((o, i), g) in o.iter_mut().zip(*i).zip(&gains) {
                        *o = *i * pre * *g;
                    }
                }
            }
        }
        Ok(())
    })
}
