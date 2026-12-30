//! Overlap z-order, looping, unique copy, silence, loudness, stretch, and merge tests.

use super::*;

#[test]
fn overlapping_clips_follow_top_clip_wins_and_z_order_front_back() {
    let mut m = Multitrack::new("Overlap", RATE, BitDepthSetting::Float32).unwrap_or_else(|e| panic!("{e}"));
    let t = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    let n = (RATE / 2) as usize;
    let low = ModelBuffer { sample_rate: RATE, channels: vec![vec![0.25; n]; 2] };
    let high = ModelBuffer { sample_rate: RATE, channels: vec![vec![-0.75; n]; 2] };
    let _a = m.add_clip_buffer(t, "A", "a.wav", low, 0.0).unwrap_or_else(|e| panic!("{e}"));
    let b = m.add_clip_buffer(t, "B", "b.wav", high, 0.25).unwrap_or_else(|e| panic!("{e}"));
    // Clip B was added after A so B is on top in the overlap region [0.25s..0.50s].
    let rendered = crate::mtplay::render(&m, 0, RATE as usize);
    let mid_a = rendered[0][(RATE / 8) as usize];
    let mid_overlap = rendered[0][(RATE * 3 / 8) as usize];
    let mid_b = rendered[0][(RATE * 5 / 8) as usize];
    assert!((mid_a - 0.25).abs() < 0.02, "first half should play clip A, got {mid_a}");
    assert!((mid_overlap - (-0.75)).abs() < 0.02, "overlap should play top clip B only (no sum), got {mid_overlap}");
    assert!((mid_b - (-0.75)).abs() < 0.02, "tail should play clip B, got {mid_b}");

    // Send B to back: now A wins in the overlap region.
    m.send_clips_to_back(&[b]);
    let rendered_back = crate::mtplay::render(&m, 0, RATE as usize);
    let mid_overlap2 = rendered_back[0][(RATE * 3 / 8) as usize];
    assert!((mid_overlap2 - 0.25).abs() < 0.02, "after send_to_back, A must win overlap, got {mid_overlap2}");

    // Bring B back to front: B wins again.
    m.bring_clips_to_front(&[b]);
    let rendered_front = crate::mtplay::render(&m, 0, RATE as usize);
    let mid_overlap3 = rendered_front[0][(RATE * 3 / 8) as usize];
    assert!((mid_overlap3 - (-0.75)).abs() < 0.02, "after bring_to_front, B must win overlap, got {mid_overlap3}");
}

#[test]
fn looped_clip_expands_audio_cycles_when_extended() {
    let mut m = Multitrack::new("Loop", RATE, BitDepthSetting::Float32).unwrap_or_else(|e| panic!("{e}"));
    let t = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    let n = (RATE / 4) as usize;
    let buf = ModelBuffer { sample_rate: RATE, channels: vec![vec![0.4; n]; 2] };
    let c = m.add_clip_buffer(t, "Beat", "beat.wav", buf, 0.0).unwrap_or_else(|e| panic!("{e}"));
    assert!(m.toggle_clip_loop(c).unwrap_or_else(|e| panic!("{e}")));
    assert!(m.is_clip_looped(c));
    if let Some(cm) = m.session.find_clip_mut(c) {
        cm.length = (n * 3) as i64;
    }
    let rendered = crate::mtplay::render(&m, 0, n * 3);
    let sample_cycle3 = rendered[0][n * 2 + n / 2];
    assert!((sample_cycle3 - 0.4).abs() < 0.02, "third loop cycle must repeat source audio, got {sample_cycle3}");
}

#[test]
fn merge_unique_silence_loudness_stretch_markers_and_clip_rack() {
    let (mut m, [a, ..], [x, y]) = session();
    // Convert to unique copy allocates a fresh source ID without touching sibling clips.
    let orig_src = m.clip(x).and_then(|c| c.source()).unwrap_or_else(|| panic!("src"));
    let copied = m.duplicate_clips_to(&[x], a, 4 * i64::from(RATE), false).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip(copied[0]).and_then(|c| c.source()), Some(orig_src));
    let uniq_src = m.convert_clip_to_unique(copied[0]).unwrap_or_else(|e| panic!("{e}"));
    assert_ne!(uniq_src, orig_src);

    // Silence selection inside clip x [0.25s..0.5s].
    let changed = m.silence_selection_in_clips(&[x], i64::from(RATE / 4), i64::from(RATE / 2)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(changed, 1);
    let rendered = crate::mtplay::render(&m, i64::from(RATE / 4) + 100, 1000);
    assert!(rendered[0].iter().all(|v| v.abs() < 1e-5), "silenced slice must be zero");

    // Match clip loudness shifts gain_db toward target.
    let before_lufs = m.measure_clip_lufs(y).unwrap_or_else(|| panic!("lufs"));
    assert!(before_lufs.is_finite());
    let matched = m.match_clips_loudness(&[y], -16.0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(matched, 1);
    let after_lufs = m.measure_clip_lufs(y).unwrap_or_else(|| panic!("lufs"));
    assert!((after_lufs - (-16.0)).abs() < 0.25, "expected ~-16 LUFS, got {after_lufs}");

    // Stretch ratio scales length proportionally.
    let old_len = m.clip(y).map_or(0, |c| c.length);
    m.set_clip_stretch(y, 1.5).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip(y).map_or(0, |c| c.length), ((old_len as f64) * 1.5).round() as i64);

    // Apply Clip Effects rack (Invert) flips clip polarity without mutating sibling clips.
    let mut cfg = RackConfig::new();
    cfg.slots[0].effect = Some("invert".to_string());
    cfg.slots[0].enabled = true;
    let pre = m.source_buffer(uniq_src).unwrap_or_else(|e| panic!("{e}")).channels[0][10];
    let _ = m.apply_rack_to_clip(copied[0], &cfg).unwrap_or_else(|e| panic!("{e}"));
    let post_src = m.clip(copied[0]).and_then(|c| c.source()).unwrap_or_else(|| panic!("src"));
    let post = m.source_buffer(post_src).unwrap_or_else(|e| panic!("{e}")).channels[0][10];
    assert!((post + pre).abs() < 1e-4, "invert clip rack should negate sample: pre={pre}, post={post}");

    // Merge clips replaces x + y with one bounced clip on track a.
    let merged = m.merge_clips(&[x, y]).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(merged.len(), 1);
    assert!(m.clip(merged[0]).is_some());
    assert!(m.clip(x).is_none() && m.clip(y).is_none());

    // Insert silence clip + typed markers.
    let sil = m.add_silence_clip(a, 10.0, 0.5).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip(sil).map_or(0, |c| c.length), i64::from(RATE / 2));
    let idx = m.add_typed_marker("subclip", "Subclip", 0, i64::from(RATE)).unwrap_or_else(|e| panic!("{e}"));
    assert!(idx >= 1);
    assert!(m.session.markers.iter().any(|mk| mk.comments == "type=subclip"));
}
