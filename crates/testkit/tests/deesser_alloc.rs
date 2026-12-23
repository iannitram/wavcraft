//! The default DeEsser must not allocate while the Effects Rack runs it on the audio thread. It
//! lives here because `wavcraft-core` forbids the `unsafe` a counting allocator needs.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use wavcraft_core::rack::MAX_BLOCK;

std::thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

/// The system allocator, counting the calling thread's requests for memory.
struct Counting;

// SAFETY: every call goes to `System` unchanged; the counter is a const-initialised thread local
// without a destructor, so touching it never allocates.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        // SAFETY: the caller's contract is passed on.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract is passed on.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        // SAFETY: the caller's contract is passed on.
        unsafe { System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn the_default_deesser_stream_does_not_allocate_per_block() {
    let effect = wavcraft_core::effects::all().iter().find(|e| e.id() == "deesser").expect("the de-esser");
    let params: Vec<f64> = effect.parameters().iter().map(|p| p.default).collect();
    let mut stream = effect.stream(&params, 2, 48_000).expect("a stream").expect("live use");
    let input = vec![0.25f32; MAX_BLOCK];
    let (mut left, mut right) = (vec![0.0f32; MAX_BLOCK], vec![0.0f32; MAX_BLOCK]);
    let before = ALLOCATIONS.with(Cell::get);
    // The first block is the one that used to grow the scratch buffers.
    for _ in 0..2 {
        stream.process_block(&[&input, &input], &mut [&mut left, &mut right]);
    }
    assert_eq!(ALLOCATIONS.with(Cell::get) - before, 0);
}
