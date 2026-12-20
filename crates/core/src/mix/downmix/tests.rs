use super::*;

/// Helper for approximate floating point comparisons.
fn approx_eq(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

#[test]
fn raw_unit_vectors() {
    assert_eq!(downmix_51_to_stereo_raw(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0]), [1.0, 0.0]);
    assert_eq!(downmix_51_to_stereo_raw(&[0.0, 1.0, 0.0, 0.0, 0.0, 0.0]), [0.0, 1.0]);
    assert!(approx_eq(downmix_51_to_stereo_raw(&[0.0, 0.0, 1.0, 0.0, 0.0, 0.0])[0], MIX_GAIN));
    assert!(approx_eq(downmix_51_to_stereo_raw(&[0.0, 0.0, 1.0, 0.0, 0.0, 0.0])[1], MIX_GAIN));
    assert_eq!(downmix_51_to_stereo_raw(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0]), [0.0, 0.0]);
    assert!(approx_eq(downmix_51_to_stereo_raw(&[0.0, 0.0, 0.0, 0.0, 1.0, 0.0])[0], MIX_GAIN));
    assert_eq!(downmix_51_to_stereo_raw(&[0.0, 0.0, 0.0, 0.0, 1.0, 0.0])[1], 0.0);
    assert_eq!(downmix_51_to_stereo_raw(&[0.0, 0.0, 0.0, 0.0, 0.0, 1.0])[0], 0.0);
    assert!(approx_eq(downmix_51_to_stereo_raw(&[0.0, 0.0, 0.0, 0.0, 0.0, 1.0])[1], MIX_GAIN));

    let result = downmix_51_to_stereo_raw(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
    assert!(approx_eq(result[0], 2.414_213_6));
    assert!(approx_eq(result[1], 2.414_213_6));
}

#[test]
fn raw_all_ones() {
    let result = downmix_51_to_stereo_raw(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
    assert!(approx_eq(result[0], 2.414_213_6));
    assert!(approx_eq(result[1], 2.414_213_6));
}

#[test]
fn normalised_unit_vectors() {
    assert!(approx_eq(downmix_51_to_stereo(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0])[0], 0.414_213_57));
    assert_eq!(downmix_51_to_stereo(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0])[1], 0.0);
    assert_eq!(downmix_51_to_stereo(&[0.0, 1.0, 0.0, 0.0, 0.0, 0.0])[0], 0.0);
    assert!(approx_eq(downmix_51_to_stereo(&[0.0, 1.0, 0.0, 0.0, 0.0, 0.0])[1], 0.414_213_57));

    let result = downmix_51_to_stereo(&[0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
    assert!(approx_eq(result[0], 0.292_893_2));
    assert!(approx_eq(result[1], 0.292_893_2));

    assert_eq!(downmix_51_to_stereo(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0])[0], 0.0);
    assert_eq!(downmix_51_to_stereo(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0])[1], 0.0);
    assert!(approx_eq(downmix_51_to_stereo(&[0.0, 0.0, 0.0, 0.0, 1.0, 0.0])[0], 0.292_893_2));
    assert_eq!(downmix_51_to_stereo(&[0.0, 0.0, 0.0, 0.0, 1.0, 0.0])[1], 0.0);
    assert_eq!(downmix_51_to_stereo(&[0.0, 0.0, 0.0, 0.0, 0.0, 1.0])[0], 0.0);
    assert!(approx_eq(downmix_51_to_stereo(&[0.0, 0.0, 0.0, 0.0, 0.0, 1.0])[1], 0.292_893_2));

    let result = downmix_51_to_stereo(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
    assert!(approx_eq(result[0], 1.0));
    assert!(approx_eq(result[1], 1.0));
}

#[test]
fn normalised_all_ones() {
    let result = downmix_51_to_stereo(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
    assert!(approx_eq(result[0], 1.0));
    assert!(approx_eq(result[1], 1.0));
}

#[test]
fn normalised_silence_and_negative() {
    assert_eq!(downmix_51_to_stereo(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0]), [0.0, 0.0]);
    let result = downmix_51_to_stereo(&[-1.0, -1.0, -1.0, -1.0, -1.0, -1.0]);
    assert!(approx_eq(result[0], -1.0));
    assert!(approx_eq(result[1], -1.0));
}

#[test]
fn lfe_only_is_silent() {
    assert_eq!(downmix_51_to_stereo_raw(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0]), [0.0, 0.0]);
}

#[test]
fn centre_only_is_minus_3db_to_both() {
    let result = downmix_51_to_stereo_raw(&[0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
    assert!(approx_eq(result[0], MIX_GAIN));
    assert!(approx_eq(result[1], MIX_GAIN));
}

#[test]
fn interleaved_two_frames() {
    let mut output = Vec::new();
    downmix_51_interleaved(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0], &mut output);
    assert_eq!(output.len(), 4);
    assert!(approx_eq(output[0], 0.414_213_57));
    assert_eq!(output[1], 0.0);
    assert!(approx_eq(output[2], 1.0));
    assert!(approx_eq(output[3], 1.0));
}

#[test]
fn interleaved_ignores_partial_frame() {
    let mut output = Vec::new();
    downmix_51_interleaved(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5], &mut output);
    assert_eq!(output.len(), 4);
    assert!(approx_eq(output[0], 0.414_213_57));
    assert_eq!(output[1], 0.0);
    assert!(approx_eq(output[2], 1.0));
    assert!(approx_eq(output[3], 1.0));
}

#[test]
fn interleaved_empty_and_clears_output() {
    let mut output = Vec::new();
    downmix_51_interleaved(&[], &mut output);
    assert_eq!(output.len(), 0);

    output = vec![1.0, 2.0];
    downmix_51_interleaved(&[], &mut output);
    assert_eq!(output.len(), 0);
}
