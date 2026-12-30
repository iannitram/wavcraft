//! Coarse/fine ruler tick division and snap-switch target tests (f49).

use wavcraft_core::actions::{Editor, id_by_name};
use wavcraft_core::doc::edit::ChannelMask;
use wavcraft_core::doc::history::History;
use wavcraft_core::snap::{SnapSettings, major_step, minor_divisions, minor_step, ruler_minor_tick_near, ruler_tick_near, snap_frame};

use super::{RATE, TempDir, doc_from, flip_stereo, on};

fn only(coarse: bool, fine: bool) -> SnapSettings {
    SnapSettings { ruler_coarse: coarse, ruler_fine: fine, edges: false, ..on() }
}

#[test]
fn minor_ticks_divide_the_major_step() {
    // 100 frames a pixel at 48 kHz: major 0.5 s, five minor ticks of 0.1 s.
    assert_eq!(major_step(100.0, RATE), 0.5);
    assert_eq!(minor_divisions(0.5), 5);
    assert!((minor_step(0.5) - 0.1).abs() < 1e-12);
    // 1 s -> ten of 0.1 s; 2 s -> four of 0.5 s; 60 s -> six of 10 s.
    assert!((minor_step(1.0) - 0.1).abs() < 1e-12);
    assert!((minor_step(2.0) - 0.5).abs() < 1e-12);
    assert!((minor_step(60.0) - 10.0).abs() < 1e-12);
    // Every step ruler_step can return divides into whole minor ticks (no zero, no overshoot).
    for s in [0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0, 3600.0] {
        let n = minor_divisions(s);
        assert!(n >= 2 && (minor_step(s) * f64::from(n) - s).abs() < 1e-9, "step {s}");
    }
}

#[test]
fn coarse_and_fine_ticks_differ_at_each_zoom() {
    // Computed by hand. Zoom 100 fpp: major 0.5 s (24,000 frames), minor 0.1 s (4,800 frames).
    assert_eq!(ruler_tick_near(31_000, 100.0, RATE), 24_000);
    assert_eq!(ruler_minor_tick_near(31_000, 100.0, RATE), 28_800);
    assert_eq!(ruler_minor_tick_near(33_000, 100.0, RATE), 33_600);
    // Zoom 1000 fpp: 110,000 frames = 2.29 s -> major 5 s (240,000), minor 1 s (48,000).
    assert_eq!(major_step(1000.0, RATE), 5.0);
    assert_eq!(ruler_tick_near(130_000, 1000.0, RATE), 240_000);
    assert_eq!(ruler_minor_tick_near(130_000, 1000.0, RATE), 144_000);
    // Zoom 4 fpp: 440 frames = 9.2 ms -> major 10 ms (480), minor 1 ms (48).
    assert_eq!(major_step(4.0, RATE), 0.01);
    assert_eq!(ruler_tick_near(700, 4.0, RATE), 480);
    assert_eq!(ruler_minor_tick_near(700, 4.0, RATE), 720);
}

#[test]
fn coarse_only_snaps_to_major_ticks_fine_to_minor_ones() {
    let t = TempDir::new("ruler");
    let doc = doc_from(&t.0, &[vec![0.0; 300_000]]);
    let snap = |s: &SnapSettings, fpp: f64, frame: u64| snap_frame(&doc, s, ChannelMask::ALL, fpp, &[], frame);
    // 100 fpp: reach is 800 frames. Minor tick 28,800 is 800 from 28,000; the major 24,000 is not near.
    assert_eq!(snap(&only(true, false), 100.0, 28_000), 28_000, "coarse ignores a minor tick");
    assert_eq!(snap(&only(false, true), 100.0, 28_000), 28_800, "fine takes it");
    assert_eq!(snap(&only(true, false), 100.0, 24_500), 24_000, "coarse takes a major tick");
    assert_eq!(snap(&only(false, true), 100.0, 24_500), 24_000, "fine includes the major ticks");
    assert_eq!(snap(&only(true, true), 100.0, 24_500), 24_000);
    // Neither: the ruler is not a target.
    assert_eq!(snap(&only(false, false), 100.0, 24_500), 24_500);
    // Zoomed far out (1000 fpp, reach 8,000 frames): major 5 s = 240,000, minor 1 s = 48,000.
    assert_eq!(snap(&only(true, false), 1000.0, 236_000), 240_000);
    assert_eq!(snap(&only(true, false), 1000.0, 150_000), 150_000);
    assert_eq!(snap(&only(false, true), 1000.0, 150_000), 144_000);
    // Zoomed far in (4 fpp, reach 32 frames): major 480, minor 48.
    assert_eq!(snap(&only(true, false), 4.0, 700), 700);
    assert_eq!(snap(&only(false, true), 4.0, 700), 720);
}

#[test]
fn the_edges_switch_controls_listed_targets() {
    let t = TempDir::new("edges");
    let doc = doc_from(&t.0, &[vec![0.0; 100_000]]);
    let mut s = SnapSettings { ruler_coarse: false, ..on() };
    assert_eq!(snap_frame(&doc, &s, ChannelMask::ALL, 100.0, &[10_300], 10_000), 10_300);
    s.edges = false;
    assert_eq!(snap_frame(&doc, &s, ChannelMask::ALL, 100.0, &[10_300], 10_000), 10_000);
}

#[test]
fn the_snap_actions_flip_their_own_switch_only() {
    let t = TempDir::new("actions");
    let doc = doc_from(&t.0, &flip_stereo());
    let mut e = Editor::new(History::new(doc, u64::MAX));
    assert_eq!((e.snap.ruler_coarse, e.snap.ruler_fine, e.snap.edges), (true, false, true), "coarse and edges on, fine off by default");
    for (name, get) in [
        ("view.snap.ruler_coarse.toggle", (|s: &SnapSettings| s.ruler_coarse) as fn(&SnapSettings) -> bool),
        ("view.snap.ruler_fine.toggle", |s| s.ruler_fine),
        ("view.snap.edges.toggle", |s| s.edges),
    ] {
        let id = id_by_name(name).unwrap_or_else(|| panic!("{name} exists"));
        let before = e.snap;
        let out = e.run(id, 0..0).unwrap();
        assert!(out.message.is_some_and(|m| m.contains("on") || m.contains("off")));
        assert_ne!(get(&before), get(&e.snap), "{name} flips its flag");
        assert_eq!((before.enabled, before.zero_crossings), (e.snap.enabled, e.snap.zero_crossings), "{name} leaves the others");
        e.run(id, 0..0).unwrap();
        assert_eq!(e.snap, before, "{name} twice is a no-op");
    }
}
