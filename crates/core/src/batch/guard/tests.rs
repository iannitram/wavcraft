//! The queue check looks at each file a fixed number of times, however long the queue is.

use std::cell::Cell;
use std::path::PathBuf;

use super::refusals;
use crate::batch::Job;

thread_local! {
    /// How often this thread has asked the disk which file a path is.
    pub(super) static LOOKUPS: Cell<usize> = const { Cell::new(0) };
}

#[test]
fn the_queue_check_looks_at_each_input_and_output_once() {
    let rows = 200;
    let inputs: Vec<PathBuf> = (0..rows).map(|n| PathBuf::from(format!("in/{n}.wav"))).collect();
    let job = Job { inputs, ops: Vec::new(), out_dir: PathBuf::from("out"), pattern: "{name}".into(), sample_type: None, overwrite: false };
    LOOKUPS.with(|n| n.set(0));
    assert!(refusals(&job).iter().all(Option::is_none));
    assert_eq!(LOOKUPS.with(Cell::get), 2 * rows);
}
