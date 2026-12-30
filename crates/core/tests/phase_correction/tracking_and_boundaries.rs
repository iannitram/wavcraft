//! Tracking mode, chunk boundary continuity, undo, and selection-range tests.

use super::*;

#[test]
fn track_mode_follows_a_lag_that_steps_halfway() {
    let tmp = TempDir::new("track");
    let l = noise(FRAMES, 5);
    let half = FRAMES / 2;
    let r: Vec<f32> = (0..FRAMES)
        .map(|k| {
            let lag = if k < half { 10 } else { 20 };
            if k >= lag { l[k - lag] } else { 0.0 }
        })
        .collect();
    let d = doc(&tmp.0, &[l.clone(), r]);
    let out = run(&d, "mode=track window_ms=100");
    let win = (RATE as usize) / 10;
    let a = corr(&out[0][200..half - win], &out[1][200..half - win]);
    let b = corr(&out[0][half + 2 * win..FRAMES - 200], &out[1][half + 2 * win..FRAMES - 200]);
    assert!(a >= 0.95 && b >= 0.95, "first half {a}, second half {b}");
    let max_step = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    let limit = 2.0 * l.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    for (c, ch) in out.iter().enumerate() {
        assert!(max_step(&ch[half - 2 * win..half + 2 * win]) <= limit, "channel {c} steps too far at the change");
    }
}

#[test]
fn chunk_joins_give_the_same_result_as_a_single_pass() {
    let tmp = TempDir::new("join");
    let l = noise(FRAMES, 6);
    let r = delayed(&l, 37);
    let d = doc(&tmp.0, &[l.clone(), r.clone()]);
    for args in ["mode=global", "mode=track window_ms=50"] {
        let chunked = run(&d, args);
        let params = parse_params(fx(), args).unwrap();
        let ctx = RunContext { doc: &d, range: 0..FRAMES as u64, channels: vec![0, 1], sample_rate: RATE };
        let mut r_run = fx().begin(&params, &ctx).unwrap().expect("a run");
        let mut single = vec![vec![0.0f32; FRAMES]; 2];
        {
            let (a, b) = single.split_at_mut(1);
            r_run.process(0, &[&l, &r], &mut [&mut a[0][..], &mut b[0][..]]).unwrap();
        }
        for (c, (x, y)) in chunked.iter().zip(&single).enumerate() {
            for (k, (p, q)) in x.iter().zip(y).enumerate() {
                assert!((p - q).abs() <= 1e-6, "{args}: channel {c} frame {k}");
            }
        }
    }
}

#[test]
fn one_undo_restores_and_is_named_for_the_effect() {
    let tmp = TempDir::new("undo");
    let l = noise(20_000, 7);
    let r = delayed(&l, 30);
    let d = doc(&tmp.0, &[l, r]);
    let before = read_all(&d);
    let mut e = Editor::new(History::new(d, u64::MAX));
    e.crossfades = Crossfades::NONE;
    let i = effects::all().iter().position(|x| x.id() == "phase_correction").unwrap() as u16;
    e.run_effect(i, parse_params(fx(), "").unwrap(), 0..0).unwrap();
    assert_eq!(e.history.undo_label(), Some("Automatic Phase Correction"));
    assert_ne!(read_all(e.history.current()), before);
    e.run(ActionId::Undo, 0..0).unwrap();
    assert_eq!(read_all(e.history.current()), before);
}

#[test]
fn a_selection_not_at_frame_zero_is_corrected_and_the_rest_is_untouched() {
    let tmp = TempDir::new("selection");
    let l = noise(FRAMES, 8);
    let r = delayed(&l, 25);
    let d = doc(&tmp.0, &[l.clone(), r.clone()]);
    let range = 9_000u64..(FRAMES as u64 - 5_000);
    let (s, e) = (range.start as usize, range.end as usize);
    for args in ["mode=global", "mode=track window_ms=50"] {
        let params = parse_params(fx(), args).unwrap();
        let cancel = AtomicBool::new(false);
        let edit = effects::apply(fx(), &params, &d, range.clone(), ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
        let out = read_all(&edit.state);
        assert_eq!(&out[0][..s], &l[..s], "{args}: before the range");
        assert_eq!(&out[0][e..], &l[e..], "{args}: after the range");
        assert_eq!(&out[1][..s], &r[..s]);
        let skip = s + 5_000;
        let c = corr(&out[0][skip..e - 100], &out[1][skip..e - 100]);
        assert!(c >= 0.99, "{args}: correlation {c}");
    }
}
