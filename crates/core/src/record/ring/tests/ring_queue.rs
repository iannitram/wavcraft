//! Tests for the capture `Ring` queue, pause behavior, latency reporting, and threading.

use super::*;

#[test]
fn a_ring_with_a_monitor_copies_even_while_paused_and_reports_latency() {
    let m = MonitorRing::new(16, 2);
    let ring = Ring::with_monitor(16, 2, Some(m.clone()));
    ring.set_paused(true);
    assert_eq!(ring.push(&[0.1, 0.2, 0.3, 0.4]), 0, "the take discards while paused");
    let mut out = [0.0f32; 4];
    assert_eq!(m.pop_into(&mut out), 2, "the monitor still hears the input");
    assert_eq!(out, [0.1, 0.2, 0.3, 0.4]);
    assert_eq!(ring.reported_latency_us(), None);
    ring.set_reported_latency_us(12_500);
    assert_eq!(ring.reported_latency_us(), Some(12_500));
    // A monitor with the wrong channel count is not attached.
    let odd = Ring::with_monitor(16, 1, Some(m.clone()));
    odd.push(&[0.9]);
    assert_eq!(m.pop_into(&mut out), 0);
}

#[test]
fn ring_keeps_order_wraps_and_drops_whole_frames() {
    let ring = Ring::new(4, 2);
    assert_eq!(ring.push(&[1.0, -1.0, 2.0, -2.0, 3.0, -3.0]), 3);
    // One frame of room: of two pushed, one is kept and one dropped.
    assert_eq!(ring.push(&[4.0, -4.0, 5.0, -5.0]), 1);
    assert_eq!(ring.dropped_frames(), 1);
    let mut out = Vec::new();
    assert_eq!(ring.pop(&mut out, 3), 3);
    assert_eq!(out, [1.0, -1.0, 2.0, -2.0, 3.0, -3.0]);
    // Wrap around the end of the storage; an odd trailing sample is ignored, not queued.
    assert_eq!(ring.push(&[6.0, -6.0, 7.0, -7.0, 8.0]), 2);
    out.clear();
    assert_eq!(ring.pop(&mut out, 10), 3);
    assert_eq!(out, [4.0, -4.0, 6.0, -6.0, 7.0, -7.0]);
    assert!(ring.is_empty());
    assert_eq!(ring.take_peak(), 7.0);
    assert_eq!(ring.take_peak(), 0.0);
}

#[test]
fn ring_between_two_threads_loses_and_reorders_nothing() {
    let ring = Ring::new(1024, 1);
    let producer = ring.clone();
    let total = 200_000usize;
    let t = std::thread::spawn(move || {
        let mut i = 0usize;
        while i < total {
            let end = (i + 100).min(total);
            let block: Vec<f32> = (i..end).map(|v| v as f32).collect();
            let n = producer.push(&block);
            i += n;
            if n < block.len() {
                std::thread::yield_now();
            }
        }
    });
    let mut got = 0usize;
    let mut out = Vec::new();
    while got < total {
        out.clear();
        let n = ring.pop(&mut out, 512);
        for (k, v) in out.iter().enumerate() {
            assert_eq!(*v, (got + k) as f32);
        }
        got += n;
    }
    t.join().unwrap();
}

#[test]
fn a_pause_discards_input_without_counting_a_drop() {
    let ring = Ring::new(100, 2);
    assert_eq!(ring.push(&[0.1; 20]), 10);
    ring.set_paused(true);
    assert!(ring.is_paused());
    assert_eq!(ring.push(&[0.9; 20]), 0);
    assert_eq!((ring.dropped_frames(), ring.accepted_frames()), (0, 10));
    ring.set_paused(false);
    assert_eq!(ring.push(&[0.2; 10]), 5);
    assert_eq!(ring.accepted_frames(), 15);
    let mut out = Vec::new();
    assert_eq!(ring.pop(&mut out, 100), 15);
    assert!(out[..20].iter().all(|v| *v == 0.1) && out[20..].iter().all(|v| *v == 0.2), "the paused stretch is absent");
}

#[test]
fn a_slow_writer_shows_as_dropped_frames_not_a_stall() {
    let ring = Ring::new(100, 1);
    for _ in 0..5 {
        ring.push(&[0.0; 50]);
    }
    assert_eq!(ring.dropped_frames(), 150);
}
