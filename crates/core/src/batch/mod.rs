//! Batch Process (f73, roadmap B158/B159): run a chain of operations over a list of files, one
//! file at a time, and save each result as a WAV in an output folder.
//!
//! **Streaming.** Each file is opened into its own session store ([`crate::io::open`]), measured
//! and written 64 K frames at a time ([`crate::save::save_wav_transformed`]), and the store is
//! dropped (its session folder removed) before the next file starts. No file is ever held whole in
//! memory.
//!
//! **The user's files are not touched.** Inputs are only read. An output is never written over
//! an existing file unless [`Job::overwrite`] is on (default off), and a row writes over its own
//! input only then. A save goes through a temporary file and a rename, so a failure leaves
//! nothing half-written. Whatever the option says, a row whose output is another row's input is
//! refused (decided before the run starts), and so is a row whose output an earlier row has made.
//!
//! **Plugging in later.** The chain is a list of [`Op`] values, a small enum. Another feature
//! (Match Loudness, an effect from the effect trait, another save format) adds a variant, a
//! line in [`plan::Plan::push`] and, where it needs a measuring pass, a case in
//! [`plan::Plan::measure`]; the runner, progress, cancel and results list do not change.

mod guard;
mod plan;
mod runner;
mod types;

pub use runner::run;
pub use types::{Event, Job, Op, Outcome, output_name};
