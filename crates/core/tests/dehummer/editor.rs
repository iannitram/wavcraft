//! Tests for Output Hum Only audition, Nyquist guards, chunk continuity, and undo integration.

use super::*;

#[test]
fn output_hum_only_isolates_harmonics_and_rejects_non_hum_tones() {
    let input = tones(&[60.0, 120.0, 1000.0], RATE, RATE as usize * 3);
    let mut p = defaults();
    p[dehummer::HARMONICS] = 2.0;
    p[dehummer::SLOPE] = 0.0;
    p[dehummer::HUM_ONLY] = 1.0;
    let out = run(&input, RATE, &p);
    assert!(moved(&input, &out, 60.0, RATE).abs() < 1.5, "60 Hz hum passes in Output Hum Only");
    assert!(moved(&input, &out, 120.0, RATE).abs() < 1.5, "120 Hz harmonic passes in Output Hum Only");
    assert!(moved(&input, &out, 1000.0, RATE) < -40.0, "1000 Hz non-hum tone is strongly rejected");
}

#[test]
fn a_harmonic_above_045_of_the_sample_rate_is_skipped_without_nan() {
    // At 2 kHz the limit is 900 Hz: harmonics 6..8 of 150 Hz (900..1200 Hz) are skipped cleanly.
    let rate = 2000;
    let input = tones(&[150.0, 750.0, 950.0], rate, rate as usize * 3);
    let mut p = defaults();
    p[dehummer::FREQUENCY] = 150.0;
    p[dehummer::HARMONICS] = 8.0;
    p[dehummer::SLOPE] = 0.0;
    let out = run(&input, rate, &p);
    assert!(out.iter().all(|v| v.is_finite()));
    assert!(moved(&input, &out, 750.0, rate) <= -45.0, "5th harmonic below 0.45*sr is cut");
    assert!(moved(&input, &out, 950.0, rate).abs() < 0.5, "tone above 0.45*sr is untouched");
}

#[test]
fn chunked_output_equals_one_pass_for_a_selection_starting_off_zero() {
    let frames = BLOCK_FRAMES * 2 + 5000;
    let input = tones(&[60.0, 120.0, 1000.0], RATE, frames);
    let tmp = TempDir::new("chunks");
    let d = doc(&tmp.0, RATE, std::slice::from_ref(&input));
    let range = 1234..(frames as u64 - 777);
    let params = defaults();
    let edit = effects::apply(&DeHummer, &params, &d, range.clone(), ChannelMask::ALL, Crossfades::NONE, &AtomicBool::new(false)).unwrap();
    let mut got = vec![f32::NAN; frames];
    assert_eq!(edit.state.read(0, 0, &mut got).unwrap(), frames);

    let ctx = RunContext { doc: &d, range: range.clone(), channels: vec![0], sample_rate: RATE };
    let mut one = DeHummer.begin(&params, &ctx).unwrap().unwrap();
    let src = &input[range.start as usize..range.end as usize];
    let mut want = vec![0.0f32; src.len()];
    one.process(range.start, &[src], &mut [&mut want[..]]).unwrap();

    assert_eq!(&got[..range.start as usize], &input[..range.start as usize], "before the selection untouched");
    assert_eq!(&got[range.end as usize..], &input[range.end as usize..], "after the selection untouched");
    let mut worst = 0.0f32;
    for (a, b) in got[range.start as usize..range.end as usize].iter().zip(&want) {
        worst = worst.max((a - b).abs());
    }
    assert!(worst <= 1e-6, "chunked vs one pass differ by {worst}");
    assert!(want.iter().any(|v| v.abs() > 0.01), "the comparison is not all silence");
}

#[test]
fn it_runs_from_the_editor_as_one_undo_step_and_validates_q_bounds() {
    let tmp = TempDir::new("undo");
    let input = tones(&[60.0, 1000.0], RATE, RATE as usize);
    let mut e = Editor::new(History::new(doc(&tmp.0, RATE, std::slice::from_ref(&input)), u64::MAX));
    e.crossfades = Crossfades::NONE;
    let i = effects::all().iter().position(|x| x.id() == "dehummer").unwrap() as u16;

    // Q = 3000 is valid (Audition Super Narrow), Q = 5000 is refused.
    let mut super_narrow = defaults();
    super_narrow[dehummer::Q] = 3000.0;
    assert!(effects::validate(&DeHummer, &super_narrow).is_ok());

    let mut bad = defaults();
    bad[dehummer::Q] = 5000.0;
    assert!(e.run_effect(i, bad.clone(), 0..0).is_err(), "q = 5000 is refused");
    assert!(effects::validate(&DeHummer, &bad).is_err());
    assert!(!e.history.can_undo(), "a refused run changes nothing");

    e.run_effect(i, defaults(), 0..0).unwrap();
    assert_eq!(e.history.undo_label(), Some("DeHummer"));
    e.history.undo().unwrap();
    assert!(!e.history.can_undo(), "one undo step takes it all back");
    let mut back = vec![f32::NAN; input.len()];
    e.history.current().read(0, 0, &mut back).unwrap();
    assert_eq!(back, input);
}
