//! Unit tests for craft-stage scopes, nesting, and thread isolation.

use super::*;
use std::sync::Mutex;

/// Verifies that creating and advancing a scope without a registered listener is safe.
#[test]
fn without_a_listener_a_scope_does_nothing() {
    // the listener below is registered by the other test, possibly first: either way this
    // scope must work and never panic
    let s = scope("idle");
    s.stage("one");
    s.stage_with("two", &[("n", 1.0)]);
    drop(s);
}

struct Recorder(Mutex<Vec<String>>);
impl Hook for Recorder {
    /// Records a scope entry event.
    fn enter(&self, id: u64, name: &'static str) {
        self.0.lock().unwrap().push(format!("enter {id} {name}"));
    }
    /// Records a stage transition event.
    fn stage(&self, id: u64, stage: &'static str, numbers: &[(&'static str, f64)]) {
        self.0.lock().unwrap().push(format!("stage {id} {stage} {numbers:?}"));
    }
    /// Records a scope leave event.
    fn leave(&self, id: u64) {
        self.0.lock().unwrap().push(format!("leave {id}"));
    }
}

static REC: Recorder = Recorder(Mutex::new(Vec::new()));

/// Register the one recorder all tests share (the hook can be set once per process).
fn listen() {
    set_hook(&REC);
    assert!(listening());
}

/// The events recorded for scope `id`.
fn events(id: u64) -> Vec<String> {
    REC.0.lock().unwrap().iter().filter(|l| l.split(' ').nth(1) == Some(&id.to_string())).cloned().collect()
}

/// Whether any stage named `stage` was recorded, for any scope.
fn any_stage(stage: &str) -> bool {
    REC.0.lock().unwrap().iter().any(|l| l.starts_with("stage ") && l.split(' ').nth(2) == Some(stage))
}

/// Verifies enter, stage, and leave ordering for a single active scope.
#[test]
fn a_listener_hears_enter_stages_and_leave_in_order() {
    listen();
    let id;
    {
        let s = scope("import");
        assert!(s.is_active());
        id = s.id;
        s.stage("parse");
        s.stage_with("relink", &[("clips", 12.0)]);
    }
    assert_eq!(
        events(id),
        [format!("enter {id} import"), format!("stage {id} parse []"), format!("stage {id} relink [(\"clips\", 12.0)]"), format!("leave {id}")]
    );
    assert!(!set_hook(&REC), "only the first listener is taken");
}

/// Verifies that the free `stage` helper updates the innermost scope on the current thread.
#[test]
fn the_free_stage_marks_the_innermost_scope_on_this_thread() {
    listen();
    stage("nest-before-any-scope");
    let outer = scope("nest.outer");
    stage("nest-o1");
    let inner_id;
    {
        let inner = scope("nest.inner");
        inner_id = inner.id;
        stage_with("nest-i1", &[("n", 2.0)]);
    }
    stage("nest-o2");
    let outer_id = outer.id;
    drop(outer);
    stage("nest-after-all-scopes");
    assert_eq!(
        events(outer_id),
        [format!("enter {outer_id} nest.outer"), format!("stage {outer_id} nest-o1 []"), format!("stage {outer_id} nest-o2 []"), format!("leave {outer_id}")]
    );
    assert_eq!(events(inner_id), [format!("enter {inner_id} nest.inner"), format!("stage {inner_id} nest-i1 [(\"n\", 2.0)]"), format!("leave {inner_id}")]);
    assert!(!any_stage("nest-before-any-scope") && !any_stage("nest-after-all-scopes"));
}

/// Verifies that dropping a moved scope on another thread preserves that thread's current scope.
#[test]
fn a_scope_dropped_on_another_thread_leaves_that_threads_scope_alone() {
    listen();
    let moved = scope("moved.here");
    let moved_id = moved.id;
    let (worker_id, done_id) = std::thread::spawn(move || {
        // the moved scope is not this thread's: a stage here before any scope marks nothing
        stage("moved-worker-without-scope");
        let own = scope("moved.worker");
        drop(moved);
        // still the worker's own scope after the moved one ended here
        stage("moved-worker-own");
        let own_id = own.id;
        drop(own);
        let after = scope("moved.worker.after");
        (own_id, after.id)
    })
    .join()
    .unwrap();
    assert!(!any_stage("moved-worker-without-scope"));
    assert_eq!(events(worker_id), [format!("enter {worker_id} moved.worker"), format!("stage {worker_id} moved-worker-own []"), format!("leave {worker_id}")]);
    assert_eq!(events(moved_id), [format!("enter {moved_id} moved.here"), format!("leave {moved_id}")]);
    // the worker's last scope ended with its value at the end of the closure
    assert_eq!(events(done_id).last(), Some(&format!("leave {done_id}")));
    // on this thread a new scope still nests and restores normally
    let next = scope("moved.next");
    stage("moved-next-stage");
    assert_eq!(events(next.id)[1], format!("stage {} moved-next-stage []", next.id));
}
