use super::*;

fn run(data: &[f32], window: u64, chunk: usize) -> (ChannelStats, Option<f64>) {
    let mut s = ChannelScan::new(0, window);
    for c in data.chunks(chunk.max(1)) {
        s.add(c);
    }
    let dr = s.dynamic_range_db();
    (s.finish(), dr)
}

#[test]
fn peak_min_max_and_where() {
    let (c, _) = run(&[0.0, 0.25, -0.5, 0.125, 0.5, -0.5], 4, 3);
    assert_eq!(c.peak, 0.5);
    assert_eq!(c.peak_frame, 2, "the first frame with the peak");
    assert_eq!((c.min, c.min_frame), (-0.5, 2));
    assert_eq!((c.max, c.max_frame), (0.5, 4));
    assert!((c.peak_db() - (-6.0206)).abs() < 1e-3);
}

#[test]
fn dc_offset_is_the_mean() {
    let (c, _) = run(&[0.25; 100], 10, 7);
    assert_eq!(c.dc_offset, 0.25);
    assert_eq!(c.dc_percent(), 25.0);
    let (c, _) = run(&[0.5, -0.5, 0.5, -0.5], 2, 4);
    assert_eq!(c.dc_offset, 0.0);
}

#[test]
fn rms_windows_have_exact_values() {
    // Windows of 4: silence, a constant 0.5, a constant 0.25, then a part-window (ignored).
    let mut d = vec![0.0f32; 4];
    d.extend([0.5; 4]);
    d.extend([0.25; 4]);
    d.extend([1.0; 2]);
    let (c, dr) = run(&d, 4, 5);
    assert_eq!(c.windows, 3);
    assert_eq!(c.rms_min, 0.0);
    assert_eq!(c.rms_max, 0.5);
    assert_eq!(c.rms_avg, 0.25);
    let total = ((4.0 * 0.25 + 4.0 * 0.0625 + 2.0) / 14.0f64).sqrt();
    assert!((c.rms_total - total).abs() < 1e-12);
    // Dynamic range skips the silent window: 0.5 over 0.25 is 6.02 dB.
    assert!((dr.unwrap() - 6.0206).abs() < 1e-3);
}

#[test]
fn a_part_window_counts_when_it_is_all_there_is() {
    let (c, _) = run(&[0.5, 0.5, 0.5], 100, 2);
    assert_eq!((c.windows, c.rms_min, c.rms_max, c.rms_avg), (1, 0.5, 0.5, 0.5));
}

#[test]
fn results_do_not_depend_on_the_chunk_size() {
    let data: Vec<f32> = (0..1000).map(|i| ((i * 37 % 200) as f32 - 100.0) / 128.0).collect();
    let whole = run(&data, 64, 1000);
    for chunk in [1, 7, 64, 65, 999] {
        assert_eq!(run(&data, 64, chunk).0, whole.0, "chunk {chunk}");
    }
}

#[test]
fn clipped_runs_need_two_in_a_row_of_one_sign() {
    let m = 1.0f32;
    let d = [0.0, m, 0.0, m, m, m, 0.5, -m, -m, m, m, 0.0, m, m];
    let (c, _) = run(&d, 4, 4);
    // Runs: frames 3-5 (3 samples), 7-8 (2, negative), 9-10 (2, positive: sign change ends the run), 12-13 (2).
    assert_eq!(c.clipped_runs, 4);
    assert_eq!(c.clipped_samples, 9);
    assert_eq!(c.clip_starts, vec![3, 7, 9, 12]);
}

#[test]
fn a_run_across_chunk_edges_is_one_run() {
    let mut d = vec![0.0f32; 10];
    d[4..9].fill(1.0);
    for chunk in [1, 2, 5, 10] {
        let (c, _) = run(&d, 4, chunk);
        assert_eq!((c.clipped_runs, c.clipped_samples, c.clip_starts.clone()), (1, 5, vec![4]), "chunk {chunk}");
    }
}

#[test]
fn a_run_at_the_end_is_counted() {
    let (c, _) = run(&[0.0, 1.0, 1.0], 4, 2);
    assert_eq!((c.clipped_runs, c.clip_starts), (1, vec![1]));
}

#[test]
fn the_first_frame_offsets_positions() {
    let mut s = ChannelScan::new(1000, 4);
    s.add(&[0.0, 1.0, 1.0, 0.5]);
    let c = s.finish();
    assert_eq!((c.peak_frame, c.clip_starts), (1001, vec![1001]));
}

#[test]
fn bit_depth_is_the_smallest_step_present() {
    let q = |bits: u32, k: i32| k as f32 / (1u32 << (bits - 1)) as f32;
    assert_eq!(run(&[q(16, 3), q(16, -20000), 0.0], 2, 3).0.bit_depth, 16);
    assert_eq!(run(&[q(8, 5), q(8, -77)], 2, 2).0.bit_depth, 8);
    assert_eq!(run(&[q(24, 1), q(24, 1234567)], 2, 2).0.bit_depth, 24);
    assert_eq!(run(&[0.5, -0.25], 2, 2).0.bit_depth, 3, "steps of 0.25 need 3 bits");
    assert_eq!(run(&[0.1, 0.2], 2, 2).0.bit_depth, 32, "float");
    assert_eq!(run(&[0.0; 5], 2, 5).0.bit_depth, 0, "silence");
}

#[test]
fn an_empty_scan_is_zeros() {
    let c = ChannelScan::new(0, 8).finish();
    assert_eq!((c.frames, c.peak, c.min, c.max, c.dc_offset, c.rms_total, c.windows), (0, 0.0, 0.0, 0.0, 0.0, 0.0, 0));
}

#[test]
fn navigation_helpers() {
    let mk = |starts: Vec<u64>| {
        let mut s = ChannelScan::new(0, 4);
        s.add(&[0.0]);
        let mut c = s.finish();
        c.clip_starts = starts;
        c
    };
    let st = Stats {
        range: 0..100,
        sample_rate: 48000,
        window_frames: 4,
        channels: vec![mk(vec![10, 50]), mk(vec![30, 50])],
        dynamic_range_db: vec![None, None],
    };
    assert_eq!(st.clip_starts(), vec![10, 30, 50]);
    assert_eq!(st.next_clip_after(10), Some(30));
    assert_eq!(st.next_clip_after(50), None);
    assert_eq!(st.prev_clip_before(30), Some(10));
    assert_eq!(st.prev_clip_before(10), None);
}
