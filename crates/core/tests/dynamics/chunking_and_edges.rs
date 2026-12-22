//! Chunking invariance, undo history, parameter validation, and edge-case tests for Dynamics.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::atomic::AtomicBool;

use wavcraft_core::actions::{ActionId, Editor, by_name};
use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::effects::{self, Effect, Run, RunContext, dynamics::Dynamics};
use wavcraft_core::store::BLOCK_FRAMES;

use super::{RATE, TempDir, db, doc, params, peak, run, sine};

/// Reference: the same run fed the whole selection in one piece.
fn one_piece(args: &str, data: &[Vec<f32>], range: std::ops::Range<u64>) -> Vec<Vec<f32>> {
    let tmp = TempDir::new("onepiece");
    let d = doc(&tmp.0, data);
    let ctx = RunContext { doc: &d, range: range.clone(), channels: (0..data.len()).collect(), sample_rate: RATE };
    let mut r: Box<dyn Run> = Dynamics.begin(&params(args), &ctx).unwrap().expect("Dynamics is stateful");
    let input: Vec<&[f32]> = data.iter().map(|c| &c[range.start as usize..range.end as usize]).collect();
    let mut out: Vec<Vec<f32>> = input.iter().map(|c| vec![0.0; c.len()]).collect();
    let mut outs: Vec<&mut [f32]> = out.iter_mut().map(|c| c.as_mut_slice()).collect();
    r.process(range.start, &input, &mut outs).unwrap();
    out
}

#[test]
fn chunked_equals_unchunked_across_a_join_with_a_selection_that_starts_late() {
    let frames = BLOCK_FRAMES * 3 + 777;
    let mk = |seed: usize| -> Vec<f32> {
        (0..frames).map(|n| 0.9 * (((n * 31 + seed) % 977) as f32 / 488.5 - 1.0) * (0.3 + 0.7 * ((n as f32 / 9000.0).sin()).abs())).collect()
    };
    let data = vec![mk(3), mk(500)];
    let range = 1234..(1234 + 2 * BLOCK_FRAMES as u64 + 300);
    for args in ["lookahead_ms=0", "lookahead_ms=3 attack_ms=2 release_ms=30 makeup_db=3"] {
        let got = run("chunked", args, &data, range.clone());
        let want = one_piece(args, &data, range.clone());
        for c in 0..2 {
            let s = range.start as usize;
            let worst = want[c].iter().enumerate().map(|(i, w)| (got[c][s + i] - w).abs()).fold(0.0f32, f32::max);
            assert!(worst <= 1e-6, "{args}: channel {c} differs by {worst}");
            assert_eq!(got[c][s - 1], data[c][s - 1], "before the selection is untouched");
            assert_eq!(got[c][range.end as usize], data[c][range.end as usize], "after the selection is untouched");
        }
    }
}

#[test]
fn one_undo_restores_and_the_step_is_named() {
    let tmp = TempDir::new("undo");
    let x = sine(-3.0, 440.0, 5000);
    let mut e = Editor::new(History::new(doc(&tmp.0, std::slice::from_ref(&x)), u64::MAX));
    e.crossfades = Crossfades::NONE;
    let i = match by_name("effect.dynamics").expect("registered").id {
        ActionId::Effect(i) => i,
        other => panic!("{other:?}"),
    };
    e.run_effect(i, params(""), 0..5000).unwrap();
    assert_eq!(e.history.undo_label(), Some("Dynamics"));
    let read = |e: &Editor| {
        let d = e.history.current();
        let mut v = vec![0.0f32; 5000];
        d.read(0, 0, &mut v).unwrap();
        v
    };
    assert_ne!(read(&e), x);
    e.history.undo().unwrap();
    assert_eq!(read(&e), x);
}

#[test]
fn out_of_range_settings_are_refused() {
    for bad in [
        "gate_db=5",
        "expand_ratio=0.5",
        "comp_ratio=21",
        "knee_db=13",
        "limit_db=-61",
        "attack_ms=0",
        "release_ms=4000",
        "lookahead_ms=11",
        "makeup_db=30",
    ] {
        assert!(effects::parse_params(&Dynamics, bad).is_err(), "{bad} should be refused");
    }
    for bad in ["gate_hold_ms=0", "limit_release_ms=1"] {
        assert!(effects::parse_params(&Dynamics, bad).is_err(), "{bad} should be refused");
    }
    let tmp = TempDir::new("refuse");
    let d = doc(&tmp.0, &[vec![0.1; 100]]);
    let mut p = params("");
    p[3] = 99.0;
    let cancel = AtomicBool::new(false);
    assert!(effects::apply(&Dynamics, &p, &d, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).is_err());
    assert!(p.len() == Dynamics.parameters().len());
}

#[test]
fn a_non_finite_sample_does_not_poison_the_rest_of_the_run() {
    let frames = RATE as usize;
    let clean = sine(-20.0, 1000.0, frames);
    let mut glitched = clean.clone();
    glitched[10_000] = f32::INFINITY;
    glitched[10_010] = f32::NAN;
    for args in ["lookahead_ms=0", "lookahead_ms=5"] {
        let a = run("clean", args, std::slice::from_ref(&clean), 0..0);
        let b = run("glitch", args, std::slice::from_ref(&glitched), 0..0);
        // well after the glitch and a release time (100 ms)
        let from = 10_010 + RATE as usize / 2;
        assert!(b[0][from..].iter().all(|v| v.is_finite()), "{args}: the output stays finite after the glitch");
        let (pa, pb) = (db(peak(&a[0][from..])), db(peak(&b[0][from..])));
        assert!((pa - pb).abs() < 0.5, "{args}: clean {pa:.2} dB, glitched {pb:.2} dB");
    }
}

#[test]
fn the_first_lookahead_frames_are_delayed_and_silent() {
    let x = vec![0.1f32; 4000];
    let out = run("delay", "lookahead_ms=5 expand_ratio=1 comp_ratio=1 limit_db=0", std::slice::from_ref(&x), 0..0);
    let l = (5.0 * RATE as f64 / 1000.0) as usize;
    assert!(out[0][..l].iter().all(|v| *v == 0.0), "the first {l} frames are silent");
    assert!((out[0][l] - 0.1).abs() < 1e-6, "then the input appears, delayed: {}", out[0][l]);
    assert!((out[0][3999] - 0.1).abs() < 1e-6);
}

#[test]
fn all_sections_off_by_default_leave_the_audio_alone() {
    let x: Vec<f32> = (0..20_000).map(|n| 0.9 * ((n * 7919 % 2001) as f32 / 1000.0 - 1.0)).collect();
    let tmp = TempDir::new("all-off");
    let d = doc(&tmp.0, std::slice::from_ref(&x));
    let cancel = AtomicBool::new(false);
    let p = effects::Params::defaults(&Dynamics);
    let edit = effects::apply(&Dynamics, &p, &d, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    let mut out = vec![0.0f32; x.len()];
    edit.state.read(0, 0, &mut out).unwrap();
    let worst = x.iter().zip(&out).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(worst <= 1e-6, "worst difference {worst}");
}
