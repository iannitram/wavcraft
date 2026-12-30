//! Chunking, masking, undo, validation, and selection tests for Graphic EQ.

use super::*;

#[test]
fn chunked_equals_one_pass() {
    let tmp = TempDir::new("chunk");
    let frames = BLOCK_FRAMES * 2 + 777;
    let (s1, s2) = (sine(700.0, frames), sine(90.0, frames));
    let input: Vec<f32> = s1.iter().zip(&s2).map(|(a, b)| a + b).collect();
    let d = doc(&tmp.0, std::slice::from_ref(&input));
    let p = settings(1, &[(5, 9.0), (8, -7.0), (14, 12.0), (3, 5.0)], 1.5);
    let chunked = read(&run(&d, &p), 0);

    let ctx = RunContext { doc: &d, range: 0..frames as u64, channels: vec![0], sample_rate: RATE };
    let mut r = geq().begin(&p, &ctx).unwrap().expect("graphic_eq has a run");
    let mut whole = vec![0.0f32; frames];
    r.process(0, &[&input], &mut [&mut whole]).unwrap();
    let worst = chunked.iter().zip(&whole).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(worst <= 1e-6, "worst difference {worst}");
    assert!(chunked.iter().zip(&input).any(|(a, b)| (a - b).abs() > 1e-3), "the filter did something");
}

#[test]
fn mask_is_respected() {
    let tmp = TempDir::new("mask");
    let data = vec![sine(1000.0, 20_000), sine(1000.0, 20_000)];
    let d = doc(&tmp.0, &data);
    let cancel = AtomicBool::new(false);
    let p = settings(0, &[(6, 12.0)], 0.0);
    let out = effects::apply(geq(), &p, &d, 0..0, ChannelMask::only(0), Crossfades::NONE, &cancel).unwrap().state;
    assert_ne!(read(&out, 0), data[0]);
    assert_eq!(read(&out, 1), data[1]);
}

#[test]
fn one_undo_restores_and_the_step_is_named() {
    let tmp = TempDir::new("undo");
    let data = vec![sine(1000.0, 30_000)];
    let s = doc(&tmp.0, &data);
    let mut e = Editor::new(History::new(s, u64::MAX));
    e.crossfades = Crossfades::NONE;
    let i = effects::all().iter().position(|x| x.id() == "graphic_eq").unwrap() as u16;
    e.run_effect(i, settings(0, &[(6, 12.0)], 0.0), 0..0).unwrap();
    assert_eq!(e.history.undo_label(), Some("Graphic EQ"));
    assert_ne!(read(e.history.current(), 0), data[0]);
    e.run(wavcraft_core::actions::ActionId::Undo, 0..0).unwrap();
    assert_eq!(read(e.history.current(), 0), data[0]);
}

/// Sliders reach -60 to +60 dB (Audition's Quick Hi-Pass Filter preset sets -60), so +61 dB is refused.
#[test]
fn sixty_one_db_is_refused() {
    assert!(effects::validate(geq(), &settings(0, &[(1, -60.0)], 0.0)).is_ok());
    let p = settings(0, &[(1, 61.0)], 0.0);
    assert!(effects::validate(geq(), &p).is_err());
    let tmp = TempDir::new("refuse");
    let d = doc(&tmp.0, &[sine(1000.0, 1000)]);
    let cancel = AtomicBool::new(false);
    assert!(effects::apply(geq(), &p, &d, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).is_err());
}

#[test]
fn a_selection_not_at_the_start_filters_from_its_own_first_frame() {
    let tmp = TempDir::new("offset");
    let frames = BLOCK_FRAMES + 20_000;
    let input = sine(900.0, frames);
    let d = doc(&tmp.0, std::slice::from_ref(&input));
    let p = settings(0, &[(6, 12.0), (7, -9.0)], 0.0);
    let range = 5_000u64..(frames as u64 - 3_000);
    let cancel = AtomicBool::new(false);
    let out = read(&effects::apply(geq(), &p, &d, range.clone(), ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap().state, 0);

    let (s, e) = (range.start as usize, range.end as usize);
    let ctx = RunContext { doc: &d, range: range.clone(), channels: vec![0], sample_rate: RATE };
    let mut r = geq().begin(&p, &ctx).unwrap().unwrap();
    let mut want = vec![0.0f32; e - s];
    r.process(range.start, &[&input[s..e]], &mut [&mut want]).unwrap();
    assert_eq!(&out[..s], &input[..s], "before the selection is untouched");
    assert_eq!(&out[e..], &input[e..], "after the selection is untouched");
    let worst = out[s..e].iter().zip(&want).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(worst <= 1e-6, "worst difference {worst}");
}
