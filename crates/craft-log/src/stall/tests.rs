use std::path::Path;
use std::time::{Duration, Instant};

use super::Watch;

const S: Duration = Duration::from_secs(1);

#[test]
fn a_short_scope_logs_its_stage_table_at_debug() {
    let w = Watch::default();
    let t0 = Instant::now();
    w.enter_at(1, "import", "main", t0);
    w.stage_at(1, "parse", &[], t0 + S / 10);
    w.stage_at(1, "relink", &[("clips", 12.0)], t0 + S / 2);
    let (level, text) = w.leave_at(1, t0 + S * 9 / 10).unwrap();
    assert_eq!(level, log::Level::Debug);
    assert_eq!(text, "stage: import took 0.9 s (start 0.1 s, parse 0.4 s, relink 0.4 s) [clips=12]");
    assert!(w.leave_at(1, t0).is_none(), "gone after leaving");
}

#[test]
fn a_stall_is_warned_at_10_s_then_every_30_s_naming_stage_and_log() {
    let w = Watch::default();
    let t0 = Instant::now();
    w.enter_at(7, "select.subject", "worker-2", t0);
    w.stage_at(7, "grabcut", &[("iteration", 3.0)], t0 + S * 2);
    assert!(w.check_at(t0 + S * 9, None).is_empty());
    let log = Path::new("/tmp/app-cli.log");
    let first = w.check_at(t0 + S * 10, Some(log));
    assert_eq!(
        first,
        ["stage: select.subject still running after 10.0 s, in stage \"grabcut\" for 8.0 s [iteration=3] (thread worker-2; log: /tmp/app-cli.log)"]
    );
    assert!(w.check_at(t0 + S * 30, Some(log)).is_empty());
    assert_eq!(w.check_at(t0 + S * 40, None).len(), 1);
    // a stage visited twice adds up, and a scope that stalled closes at warn
    w.stage_at(7, "load", &[], t0 + S * 41);
    w.stage_at(7, "grabcut", &[], t0 + S * 42);
    let (level, text) = w.leave_at(7, t0 + S * 45).unwrap();
    assert_eq!(level, log::Level::Warn);
    assert_eq!(text, "stage: select.subject took 45.0 s (start 2.0 s, grabcut 42.0 s, load 1.0 s)");
}

#[test]
fn a_second_long_scope_logs_at_info() {
    let w = Watch::default();
    let t0 = Instant::now();
    w.enter_at(3, "export", "main", t0);
    assert_eq!(w.leave_at(3, t0 + S * 3).map(|(l, _)| l), Some(log::Level::Info));
}
