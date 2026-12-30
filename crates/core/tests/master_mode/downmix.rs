//! Tests for folding stereo and 5.1 master frames and buffers down to mono.

use super::*;

#[test]
fn stereo_to_mono_is_the_mean() {
    assert_eq!(stereo_to_mono(1.0, 0.0), 0.5);
    assert_eq!(stereo_to_mono(0.0, 1.0), 0.5);
    assert_eq!(stereo_to_mono(1.0, 1.0), 1.0, "full scale stays full scale");
    assert_eq!(stereo_to_mono(-1.0, -1.0), -1.0);
    assert_eq!(stereo_to_mono(0.5, -0.5), 0.0, "opposite phase cancels");
    assert_eq!(stereo_to_mono(0.25, 0.75), 0.5);
    assert_eq!(stereo_to_mono(-1.0, 0.5), -0.25);
    assert!(stereo_to_mono(f32::NAN, 1.0).is_nan(), "samples are not checked");
}

#[test]
fn stereo_buffers_fold_frame_by_frame() {
    let out = stereo_buffers_to_mono(&[vec![1.0, 0.5, -1.0, 0.0], vec![0.0, 0.5, 1.0, 0.25]]);
    assert_eq!(out, Ok(vec![0.5, 0.5, 0.0, 0.125]));
}

#[test]
fn stereo_buffers_with_no_frames_give_no_frames() {
    assert_eq!(stereo_buffers_to_mono(&[vec![], vec![]]), Ok(Vec::new()));
}

#[test]
fn stereo_buffers_need_exactly_two_channels() {
    for n in [0usize, 1, 3, 6] {
        let chans: Vec<Vec<f32>> = (0..n).map(|_| vec![0.0; 4]).collect();
        let m = msg(stereo_buffers_to_mono(&chans));
        assert!(m.contains("needs 2 channels"), "{n}: {m}");
        assert!(m.contains(&format!("got {n}")), "{n}: {m}");
    }
    assert!(stereo_buffers_to_mono(&[vec![0.0; 4], vec![0.0; 4]]).is_ok());
}

#[test]
fn stereo_buffers_of_different_lengths_are_refused() {
    for (a, b) in [(2usize, 1usize), (1, 2), (0, 1), (1, 0)] {
        let m = msg(stereo_buffers_to_mono(&[vec![0.5; a], vec![0.5; b]]));
        assert!(m.contains("differ in length"), "{a}/{b}: {m}");
    }
}

#[test]
fn the_51_fold_to_mono_is_the_stereo_downmix_then_the_mean() {
    let frames: [[f32; 6]; 5] = [
        [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        [0.3, -0.2, 0.9, 0.5, -0.4, 0.1],
        [0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
        [1.0; 6],
        [-0.5, 0.25, -1.0, 1.0, 0.75, -0.125],
    ];
    for f in frames {
        let d = downmix_51_to_stereo_raw(&f);
        assert!(close(downmix_51_to_mono(f), (d[0] + d[1]) / 2.0), "{f:?}");
    }
}

#[test]
fn the_51_fold_to_mono_has_the_expected_levels() {
    assert!(close(downmix_51_to_mono([1.0, 0.0, 0.0, 0.0, 0.0, 0.0]), 0.5), "L");
    assert!(close(downmix_51_to_mono([0.0, 1.0, 0.0, 0.0, 0.0, 0.0]), 0.5), "R");
    assert!(close(downmix_51_to_mono([0.0, 0.0, 1.0, 0.0, 0.0, 0.0]), K), "centre at -3 dB");
    assert!(close(downmix_51_to_mono([0.0, 0.0, 0.0, 1.0, 0.0, 0.0]), 0.0), "LFE dropped");
    assert!(close(downmix_51_to_mono([0.0, 0.0, 0.0, 0.0, 1.0, 0.0]), K / 2.0), "Ls");
    assert!(close(downmix_51_to_mono([0.0, 0.0, 0.0, 0.0, 0.0, 1.0]), K / 2.0), "Rs");
    assert!(close(downmix_51_to_mono([1.0; 6]), 1.0 + 2.0 * K), "no normalisation: 2.4142135");
}

#[test]
fn the_51_buffers_fold_frame_by_frame() {
    // frame 0 is only L = 1; frame 1 is only C = 1; frame 2 is only LFE = 1.
    let chans = vec![vec![1.0, 0.0, 0.0], vec![0.0; 3], vec![0.0, 1.0, 0.0], vec![0.0, 0.0, 1.0], vec![0.0; 3], vec![0.0; 3]];
    let out = buffers_51_to_mono(&chans).unwrap();
    assert_eq!(out.len(), 3);
    assert!(close(out[0], 0.5) && close(out[1], K) && close(out[2], 0.0), "{out:?}");
}

#[test]
fn the_51_buffers_match_the_frame_function() {
    let chans: Vec<Vec<f32>> = (0..6).map(|c| (0..5).map(|i| ((c * 5 + i) as f32 * 0.37).sin()).collect()).collect();
    let out = buffers_51_to_mono(&chans).unwrap();
    assert_eq!(out.len(), 5);
    for i in 0..5 {
        let f = [chans[0][i], chans[1][i], chans[2][i], chans[3][i], chans[4][i], chans[5][i]];
        assert!(close(out[i], downmix_51_to_mono(f)), "frame {i}");
    }
}

#[test]
fn the_51_buffers_with_no_frames_give_no_frames() {
    let chans: Vec<Vec<f32>> = vec![Vec::new(); 6];
    assert_eq!(buffers_51_to_mono(&chans), Ok(Vec::new()));
}

#[test]
fn the_51_buffers_need_exactly_six_channels() {
    for n in [0usize, 1, 2, 5, 7] {
        let chans: Vec<Vec<f32>> = (0..n).map(|_| vec![0.0; 4]).collect();
        let m = msg(buffers_51_to_mono(&chans));
        assert!(m.contains("needs 6 channels"), "{n}: {m}");
        assert!(m.contains(&format!("got {n}")), "{n}: {m}");
    }
    let six: Vec<Vec<f32>> = (0..6).map(|_| vec![0.0; 4]).collect();
    assert!(buffers_51_to_mono(&six).is_ok());
}

#[test]
fn the_51_buffers_of_different_lengths_are_refused() {
    for odd in 0..6usize {
        for len in [3usize, 5] {
            let mut chans: Vec<Vec<f32>> = (0..6).map(|_| vec![0.1; 4]).collect();
            chans[odd] = vec![0.1; len];
            let m = msg(buffers_51_to_mono(&chans));
            assert!(m.contains("differ in length"), "channel {odd} len {len}: {m}");
        }
    }
}
