//! Chunk-boundary continuity, channel isolation, selection scoping, and validation tests.

use soundcraft_dsp::biquad::{Biquad, FilterType};

use super::{BLOCK_FRAMES, RATE, TempDir, channel, editor, effects, rms, run, sine};

#[test]
fn filter_memory_carries_across_chunks_with_no_click() {
    let tmp = TempDir::new("chunks");
    let n = 3 * BLOCK_FRAMES + 777;
    let input = sine(300.0, n);
    let mut e = editor(&tmp.0, std::slice::from_ref(&input));
    run(&mut e, "high_pass", "cutoff=100 slope=24", 0..0);
    let out = channel(&e, 0);
    // The same filter run over the whole signal in one piece is the reference: equal sample for sample.
    let mut chain: Vec<Biquad> =
        [0.541_196_1f32, 1.306_563].iter().map(|&q| Biquad::design(FilterType::HighPass, 100.0, q, 0.0, RATE as f32)).collect();
    let mut want = input.clone();
    for s in &mut chain {
        s.process_block(&mut want);
    }
    let worst = out.iter().zip(&want).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(worst < 1e-6, "chunked and one-piece output differ by {worst}");
    // And the step across each chunk join is no bigger than the signal's own steps.
    let own = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    for join in [BLOCK_FRAMES, 2 * BLOCK_FRAMES, 3 * BLOCK_FRAMES] {
        let step = (out[join] - out[join - 1]).abs();
        assert!(step <= own, "step {step} at chunk join {join} exceeds the largest step elsewhere {own}");
    }
    assert!(own < 0.1, "300 Hz at half scale steps at most about 0.04 per frame, got {own}");
}

#[test]
fn channels_are_filtered_separately_and_a_mask_leaves_the_others() {
    let tmp = TempDir::new("channels");
    let n = 2 * BLOCK_FRAMES + 99;
    let (l, r) = (sine(150.0, n), sine(5000.0, n));
    let mut e = editor(&tmp.0, &[l.clone(), r.clone()]);
    run(&mut e, "low_pass", "cutoff=1000 slope=12", 0..0);
    let (lo, ro) = (channel(&e, 0), channel(&e, 1));
    let mut alone = l.clone();
    let mut chain = Biquad::design(FilterType::LowPass, 1000.0, std::f32::consts::FRAC_1_SQRT_2, 0.0, RATE as f32);
    chain.process_block(&mut alone);
    assert!(lo.iter().zip(&alone).all(|(a, b)| (a - b).abs() < 1e-6), "left is filtered as if alone: the right does not leak in");
    assert!(rms(&ro[RATE as usize / 2..]) < 0.1 * rms(&r), "the 5 kHz right channel is cut");
    // only the left enabled
    let tmp2 = TempDir::new("mask");
    let mut e = editor(&tmp2.0, &[l.clone(), r.clone()]);
    e.channels = wavcraft_core::doc::edit::ChannelMask::only(0);
    run(&mut e, "high_pass", "cutoff=1000 slope=12", 0..0);
    assert_eq!(channel(&e, 1), r, "the disabled channel is untouched");
    assert!(rms(&channel(&e, 0)[RATE as usize / 2..]) < 0.1 * rms(&l), "the enabled channel is filtered");
}

#[test]
fn a_selection_is_filtered_from_rest_and_the_rest_of_the_file_is_untouched() {
    let tmp = TempDir::new("range");
    let input = sine(100.0, 3 * BLOCK_FRAMES);
    let mut e = editor(&tmp.0, std::slice::from_ref(&input));
    let sel = 10_000..150_000u64;
    run(&mut e, "notch", "freq1=100 gain1=-40 width=0", sel.clone());
    let out = channel(&e, 0);
    assert_eq!(&out[..10_000], &input[..10_000]);
    assert_eq!(&out[150_000..], &input[150_000..]);
    assert!(rms(&out[100_000..150_000]) < 0.03 * rms(&input[100_000..150_000]), "the notch has taken the 100 Hz tone out of the selection");
}

#[test]
fn out_of_range_settings_are_refused() {
    let hp = effects::find("high_pass").unwrap();
    assert!(effects::parse_params(hp, "cutoff=5").is_err());
    assert!(effects::parse_params(hp, "slope=36").is_err());
    assert!(effects::parse_params(effects::find("notch").unwrap(), "gain1=-100").is_err());
    assert!(effects::parse_params(effects::find("parametric_eq").unwrap(), "mid1_q=0").is_err());
}
