use std::time::Duration;

use super::*;

#[test]
fn monitor_ring_passes_frames_in_order_and_zero_fills() {
    let m = MonitorRing::new(8, 2);
    assert_eq!(m.push(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]), 3);
    let mut out = [9.0f32; 8];
    assert_eq!(m.pop_into(&mut out), 3);
    assert_eq!(out, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 0.0, 0.0]);
    assert_eq!(m.played_frames(), 3);
    assert_eq!(m.underrun_frames(), 1, "asked for four frames, three were there");
    assert_eq!(m.overflow_frames(), 0);
}

#[test]
fn monitor_ring_underrun_is_silence_and_not_counted_before_the_input_starts() {
    let m = MonitorRing::new(16, 1);
    let mut out = [7.0f32; 4];
    assert_eq!(m.pop_into(&mut out), 0);
    assert_eq!(out, [0.0; 4]);
    assert_eq!(m.underrun_frames(), 0, "the input has not started");
    m.push(&[0.5]);
    let mut one = [0.0f32; 1];
    m.pop_into(&mut one);
    m.pop_into(&mut out);
    assert_eq!(m.underrun_frames(), 4, "now the output is ahead of the input");
}

#[test]
fn monitor_ring_overflow_drops_new_frames_and_counts_them() {
    let m = MonitorRing::new(4, 1);
    assert_eq!(m.push(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]), 4);
    assert_eq!(m.overflow_frames(), 2);
    assert_eq!(m.push(&[7.0]), 0, "full: nothing waits for room");
    assert_eq!(m.overflow_frames(), 3);
}

#[test]
fn monitor_ring_skips_the_oldest_when_the_output_stalls_so_the_delay_stays_bounded() {
    let m = MonitorRing::new(8, 1);
    let ramp: Vec<f32> = (0..8).map(|i| i as f32).collect();
    m.push(&ramp);
    let mut out = [0.0f32; 2];
    // Eight waiting is above three quarters (6): skip down to a quarter (2), then play them.
    assert_eq!(m.pop_into(&mut out), 2);
    assert_eq!(out, [6.0, 7.0], "the newest frames are the ones kept");
    assert_eq!(m.overflow_frames(), 6);
}

#[test]
fn monitor_ring_between_two_threads_keeps_order() {
    let m = MonitorRing::new(64, 1);
    let producer = {
        let m = m.clone();
        std::thread::spawn(move || {
            let mut next = 0u32;
            while next < 20_000 {
                if m.push(&[next as f32]) == 1 {
                    next += 1;
                } else {
                    std::thread::yield_now();
                }
            }
        })
    };
    let (mut last, mut out) = (-1.0f32, [0.0f32; 16]);
    let started = std::time::Instant::now();
    while last < 19_999.0 && started.elapsed() < Duration::from_secs(20) {
        let got = m.pop_into(&mut out);
        for v in &out[..got] {
            assert!(*v > last, "order kept (skips allowed, repeats and reorders not): {v} after {last}");
            last = *v;
        }
        std::thread::yield_now();
    }
    producer.join().unwrap();
}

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
