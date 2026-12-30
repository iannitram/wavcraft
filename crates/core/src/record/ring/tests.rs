//! Tests for the recording monitor ring buffer and capture ring queue.

use std::time::Duration;

use super::*;

#[path = "tests/ring_queue.rs"]
mod ring_queue;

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
