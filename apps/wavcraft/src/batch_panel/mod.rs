//! File › Batch Process…: a list of input files, a chain of operations, an output folder and
//! name pattern, run file by file on a worker thread (f73). The work is `wavcraft_core::batch`;
//! this is the panel, the worker and the `BATCH …` control verb.

mod control;
mod state;
mod ui;
mod worker;

pub use state::BatchPanel;
