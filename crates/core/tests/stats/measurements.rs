//! Peak, RMS, DC offset, clipping, block-size, silence, and non-finite sample tests.

use super::*;

#[test]
fn a_stereo_sine_reads_its_peak_and_rms() {
    // 1 kHz at amplitude 0.1 on both channels, 3 s: -20 dBFS peak, -23.01 dBFS RMS.
    let dir = TempDir::new("sine");
    let tone = sine(0.0, 0.1, 1000.0, 144_000);
    let st = scan_all(&doc(&dir, &[tone.clone(), tone], 4800));
    assert_eq!(st.channels.len(), 2);
    for ch in &st.channels {
        assert_eq!(ch.frames, 144_000);
        close(ch.peak_db(), -20.0, 0.01);
        close(ch.rms_total_db(), -23.0103, 0.01);
        close(ch.dc_percent(), 0.0, 0.0001);
        assert_eq!(ch.clipped_samples, 0);
    }
}

#[test]
fn an_offset_sine_reads_its_dc_offset_and_rms() {
    // 0.25 + 0.5 sin(1 kHz), 1 s, mono: peak 0.75, mean 0.25, RMS sqrt(0.1875).
    let dir = TempDir::new("dc");
    let st = scan_all(&doc(&dir, &[sine(0.25, 0.5, 1000.0, 48_000)], 4800));
    let ch = &st.channels[0];
    close(ch.peak_db(), -2.4987748, 0.001);
    close(ch.rms_total_db(), -7.269987, 0.001);
    close(ch.dc_percent(), 25.0, 0.0001);
    assert_eq!(ch.clipped_samples, 0);
}

#[test]
fn clipped_samples_count_runs_per_channel() {
    // Live behaviour: only runs of 2 or more samples at 0.9999 or beyond count; a lone one does not.
    let mut left = vec![0.0f32; 1000];
    left[10..13].fill(1.0);
    left[500] = -1.0;
    left[600] = 0.9999;
    left[700] = 1.5;
    let mut right = vec![0.0f32; 1000];
    right[3] = -1.0;
    let dir = TempDir::new("clipcount");
    let st = scan_all(&doc(&dir, &[left, right], 300));
    let (l, r) = (&st.channels[0], &st.channels[1]);
    assert_eq!((l.clipped_runs, l.clipped_samples), (1, 3));
    assert_eq!((r.clipped_runs, r.clipped_samples), (0, 0));
    close(l.peak_db(), 3.521825, 0.001);
    close(r.peak_db(), 0.0, 0.001);
    close(l.rms_total_db(), -21.39674, 0.001);
    close(r.rms_total_db(), -30.0, 0.001);
    close(l.dc_percent(), 0.44999, 0.0001);
    close(r.dc_percent(), -0.1, 0.0001);
}

#[test]
fn block_size_does_not_change_the_numbers() {
    let left = sine(0.0, 0.1, 1000.0, 96_000);
    let right = sine(0.01, 0.3, 440.0, 96_000);
    let (d1, d2) = (TempDir::new("blk-a"), TempDir::new("blk-b"));
    let whole = scan_all(&doc(&d1, &[left.clone(), right.clone()], 60_000));
    let chunked = scan_all(&doc(&d2, &[left, right], 4800));
    close(whole.channels[1].dc_percent(), 1.0, 0.001);
    for (a, b) in chunked.channels.iter().zip(&whole.channels) {
        assert_eq!(a.frames, b.frames);
        close(a.peak_db(), b.peak_db(), 1e-6);
        close(a.rms_total_db(), b.rms_total_db(), 1e-4);
        close(a.dc_percent(), b.dc_percent(), 1e-4);
        assert_eq!(a.clipped_samples, b.clipped_samples);
    }
}

#[test]
fn silence_and_an_empty_document_read_the_floor() {
    let dir = TempDir::new("silent");
    let st = scan_all(&doc(&dir, &[vec![0.0f32; 48_000]], 4800));
    let ch = &st.channels[0];
    assert_eq!(ch.frames, 48_000);
    assert!(ch.peak_db() <= -143.0, "{}", ch.peak_db());
    assert!(ch.rms_total_db() <= -143.0, "{}", ch.rms_total_db());
    close(ch.dc_percent(), 0.0, 0.0001);
    assert_eq!(ch.clipped_samples, 0);

    let dir = TempDir::new("empty");
    let st = scan_all(&doc(&dir, &[vec![], vec![]], 4800));
    assert_eq!(st.channels.len(), 2);
    for ch in &st.channels {
        assert_eq!(ch.frames, 0);
        assert_eq!(ch.clipped_samples, 0);
    }
}

#[test]
fn non_finite_samples_count_as_zero() {
    let dir = TempDir::new("nan");
    let st = scan_all(&doc(&dir, &[vec![0.5, f32::NAN, f32::INFINITY, -0.5]], 4));
    let ch = &st.channels[0];
    assert_eq!(ch.frames, 4);
    close(ch.peak_db(), -6.0206, 0.001);
    close(ch.rms_total_db(), -9.0309, 0.001);
    close(ch.dc_percent(), 0.0, 0.0001);
    assert_eq!(ch.clipped_samples, 0);
}
