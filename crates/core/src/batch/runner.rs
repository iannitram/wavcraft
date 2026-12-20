//! Sequential batch job execution, cancellation, progress reporting, and output safety checks.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::io::{OpenError, OpenOptions};
use crate::save::{SampleType, Transform, save_wav_transformed};

use super::plan::Plan;
use super::{Event, Job, Outcome, output_name};

/// Run the job. One [`Outcome`] per input, in order; the job never stops early for a failure,
/// only for `cancel` (the rest are then [`Outcome::Cancelled`]).
pub fn run(job: &Job, opts: &OpenOptions, cancel: &AtomicBool, on_event: &mut dyn FnMut(Event)) -> Vec<Outcome> {
    let total = job.inputs.len();
    let mut outcomes = Vec::with_capacity(total);
    let mut made: Vec<PathBuf> = Vec::new();
    for (index, input) in job.inputs.iter().enumerate() {
        let outcome = if cancel.load(Ordering::Relaxed) {
            Outcome::Cancelled
        } else {
            on_event(Event::Started { index, total });
            let mut report = |file: f64| on_event(Event::Progress { index, file, overall: (index as f64 + file) / total as f64 });
            let outcome = match one(job, input, index, opts, cancel, &made, &mut report) {
                Ok(output) => {
                    made.push(output.clone());
                    Outcome::Ok { output }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted && cancel.load(Ordering::Relaxed) => Outcome::Cancelled,
                Err(e) => Outcome::Failed { reason: e.to_string() },
            };
            on_event(Event::Finished { index, outcome: outcome.clone() });
            outcome
        };
        match &outcome {
            Outcome::Failed { reason } => log::warn!(target: "wavcraft_core::batch", "{}: failed: {reason}", input.display()),
            Outcome::Ok { output } => log::info!(target: "wavcraft_core::batch", "{} -> {}", input.display(), output.display()),
            Outcome::Cancelled => {}
        }
        outcomes.push(outcome);
    }
    outcomes
}

fn other(msg: impl Into<String>) -> io::Error {
    io::Error::other(msg.into())
}

/// One file: open, plan, stream out. The session store goes when `doc` drops at the end.
fn one(
    job: &Job,
    input: &Path,
    index: usize,
    opts: &OpenOptions,
    cancel: &AtomicBool,
    made: &[PathBuf],
    report: &mut dyn FnMut(f64),
) -> io::Result<PathBuf> {
    // Decide the output first, so a refused name costs no work.
    let name = output_name(&job.pattern, input, index).map_err(other)?;
    let target = job.out_dir.join(name);
    if made.contains(&target) {
        return Err(other(format!("another file in this run already made {}; use {{n}} in the pattern", target.display())));
    }
    if !job.overwrite && same_file(&target, input) {
        return Err(other("the output would replace its input (overwrite is off)"));
    }
    if !job.overwrite && target.exists() {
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

/// Do the two paths name the same file? (The target may not exist yet: its folder and name are compared.)
fn same_file(target: &Path, input: &Path) -> bool {
    let canon = |p: &Path| -> Option<PathBuf> {
        match p.canonicalize() {
            Ok(c) => Some(c),
            Err(_) => Some(p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(".")).canonicalize().ok()?.join(p.file_name()?)),
        }
    };
    match (canon(target), canon(input)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}
