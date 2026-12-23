//! Sequential batch job execution, cancellation, progress reporting, and output safety checks.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::io::{OpenError, OpenOptions};
use crate::save::{SampleType, Transform, save_wav_transformed};

use super::guard::{real_path, refusals, same_file, same_real};
use super::plan::Plan;
use super::{Event, Job, Outcome, output_name};

/// Run the job. One [`Outcome`] per input, in order; the job never stops early for a failure,
/// only for `cancel` (the rest are then [`Outcome::Cancelled`]).
pub fn run(job: &Job, opts: &OpenOptions, cancel: &AtomicBool, on_event: &mut dyn FnMut(Event)) -> Vec<Outcome> {
    let total = job.inputs.len();
    let mut outcomes = Vec::with_capacity(total);
    // Decided before any file is written, so no queued input is replaced before it is read.
    let refused = refusals(job);
    // The files the rows so far have made: a later row must not replace one of them. A row that
    // failed made nothing (a save is all or nothing), so it reserves no name.
    let mut made: Vec<(PathBuf, usize)> = Vec::new();
    for ((index, input), refusal) in job.inputs.iter().enumerate().zip(refused) {
        let outcome = if cancel.load(Ordering::Relaxed) {
            Outcome::Cancelled
        } else {
            on_event(Event::Started { index, total });
            let mut report = |file: f64| on_event(Event::Progress { index, file, overall: (index as f64 + file) / total as f64 });
            let done = match refusal.or_else(|| already_made(job, input, index, &made)) {
                Some(why) => Err(other(why)),
                None => one(job, input, index, opts, cancel, &mut report),
            };
            let outcome = match done {
                Ok(output) => Outcome::Ok { output },
                Err(e) if e.kind() == io::ErrorKind::Interrupted && cancel.load(Ordering::Relaxed) => Outcome::Cancelled,
                Err(e) => Outcome::Failed { reason: e.to_string() },
            };
            on_event(Event::Finished { index, outcome: outcome.clone() });
            outcome
        };
        match &outcome {
            Outcome::Failed { reason } => log::warn!(target: "wavcraft_core::batch", "{}: failed: {reason}", input.display()),
            Outcome::Ok { output } => {
                made.push((real_path(output), index));
                log::info!(target: "wavcraft_core::batch", "{} -> {}", input.display(), output.display());
            }
            Outcome::Cancelled => {}
        }
        outcomes.push(outcome);
    }
    outcomes
}

fn other(msg: impl Into<String>) -> io::Error {
    io::Error::other(msg.into())
}

/// Why row `index` must not run: an earlier row has made the file it would write.
fn already_made(job: &Job, input: &Path, index: usize, made: &[(PathBuf, usize)]) -> Option<String> {
    let target = job.out_dir.join(output_name(&job.pattern, input, index).ok()?);
    let real = real_path(&target);
    let (_, first) = made.iter().find(|(m, _)| same_real(m, &real))?;
    Some(format!("row {} already makes {}; use {{n}} in the name pattern", first + 1, target.display()))
}

/// One file: open, plan, stream out. The session store goes when `doc` drops at the end.
fn one(job: &Job, input: &Path, index: usize, opts: &OpenOptions, cancel: &AtomicBool, report: &mut dyn FnMut(f64)) -> io::Result<PathBuf> {
    // Decide the output first, so a refused name costs no work.
    let name = output_name(&job.pattern, input, index).map_err(other)?;
    let target = job.out_dir.join(name);
    if !job.overwrite && same_file(&target, input) {
        return Err(other("the output would replace its input (overwrite is off)"));
    }
    // Asked of the path the write will take: `new/../x` does not "exist" until `new` is made.
    if !job.overwrite && real_path(&target).exists() {
        return Err(other(format!("{} already exists (overwrite is off)", target.display())));
    }
    if job.overwrite && same_file(&target, input) {
        log::warn!(target: "wavcraft_core::batch", "overwrite is on: the output replaces its own input {}", input.display());
    }
    std::fs::create_dir_all(&job.out_dir).map_err(|e| other(format!("cannot make the output folder: {e}")))?;

    report(0.0);
    let doc = crate::io::open(input, opts, &mut |p| report(p * 0.25), cancel).map_err(|e| match e {
        OpenError::Cancelled => io::Error::new(io::ErrorKind::Interrupted, "cancelled"),
        e => other(format!("cannot read it: {e}")),
    })?;
    let mut plan = Plan::new();
    for op in &job.ops {
        plan.push(op, &doc, cancel)?;
    }
    report(0.3);
    let ty = job.sample_type.unwrap_or_else(|| SampleType::for_source(doc.source()));
    let out_channels = plan.out_channels(&doc);
    let mut apply = |input: &[Vec<f32>], n: usize, out: &mut [Vec<f32>]| -> io::Result<()> {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        plan.apply(input, n, out);
        Ok(())
    };
    save_wav_transformed(&doc, &target, ty, Transform { channels: out_channels, apply: &mut apply }, &mut |p| report(0.3 + p * 0.7)).map_err(
        |e| match e {
            crate::save::SaveError::Io(e) => e,
            e => other(e.to_string()),
        },
    )?;
    report(1.0);
    Ok(target)
}
