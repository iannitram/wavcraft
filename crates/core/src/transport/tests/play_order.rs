//! Play-order walk and run-length tests for playback plans.

use super::*;

/// The file frames played, in order, by walking `position_after` one frame at a time.
fn walk(plan: &Plan, from: f64, rev: bool, limit: usize) -> Vec<u64> {
    let mut out = Vec::new();
    let mut w = 0;
    while out.len() < limit {
        let Some(p) = plan.position_after(from, out.len() as f64, rev, &mut w) else { break };
        out.push(p.floor() as u64);
    }
    out
}

/// Builds sample playback plans (plain, skip, and looping) for play-order tests.
fn plans() -> Vec<Plan> {
    let mut skip = Plan::new(0.0, 100.0);
    skip.skip_start = 40.0;
    skip.skip_end = 60.0;
    vec![Plan::new(10.0, 50.0), skip, Plan { looping: true, ..Plan::new(10.0, 14.0) }]
}

#[test]
fn frames_from_counts_exactly_what_the_walk_plays() {
    for plan in plans() {
        for rev in [false, true] {
            let from = if rev { plan.end - 1.0 } else { plan.start };
            let n = plan.frames_from(from, rev);
            let walked = walk(&plan, from, rev, 1000).len();
            if plan.looping {
                assert!(n.is_infinite());
                assert_eq!(walked, 1000);
            } else {
                assert_eq!(n as usize, walked, "{plan:?} rev={rev}");
            }
        }
    }
    assert_eq!(Plan::new(5.0, 5.0).frames_from(5.0, false), 0.0);
}

#[test]
fn run_len_never_crosses_a_jump() {
    for plan in plans() {
        for rev in [false, true] {
            let from = if rev { plan.end - 1.0 } else { plan.start };
            let order = walk(&plan, from, rev, 300);
            let mut q = 0;
            while q < order.len() {
                let run = plan.run_len(order[q] as f64, rev) as usize;
                for k in 1..run.min(order.len() - q) {
                    let want = if rev { order[q] - k as u64 } else { order[q] + k as u64 };
                    assert_eq!(order[q + k], want, "{plan:?} rev={rev} q={q} k={k}");
                }
                q += run;
            }
        }
    }
}
