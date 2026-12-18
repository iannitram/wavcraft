use super::super::{ModelBuffer, Multitrack};
use crate::rack::RackConfig;
use soundcraft_model::{BitDepthSetting, ClipId, TrackId};

const RATE: u32 = 48_000;

fn tone(secs: f32, ch: usize) -> ModelBuffer {
    let n = (RATE as f32 * secs) as usize;
    ModelBuffer { sample_rate: RATE, channels: vec![(0..n).map(|i| (i as f32 * 0.05).sin() * 0.5).collect(); ch] }
}

/// Two stereo tracks and a mono one; a 1 s clip at 0 s and a 1 s clip at 2 s on the first.
fn session() -> (Multitrack, [TrackId; 3], [ClipId; 2]) {
    let mut m = Multitrack::new("Ops", RATE, BitDepthSetting::Float32).unwrap_or_else(|e| panic!("{e}"));
    let a = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    let b = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    let c = m.add_track(None, 1).unwrap_or_else(|e| panic!("{e}"));
    let x = m.add_clip_buffer(a, "X", "x.wav", tone(1.0, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
    let y = m.add_clip_buffer(a, "Y", "y.wav", tone(1.0, 2), 2.0).unwrap_or_else(|e| panic!("{e}"));
    (m, [a, b, c], [x, y])
}

fn start(m: &Multitrack, c: ClipId) -> i64 {
    m.clip(c).map_or(-1, |c| c.start)
}

#[test]
fn a_clip_moves_in_time_and_to_another_track_and_keeps_its_id() {
    let (mut m, [a, b, c], [x, _]) = session();
    m.move_clip(x, a, 24_000).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((m.clip_track(x), start(&m, x)), (Some(a), 24_000));
    m.move_clip(x, b, -5).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((m.clip_track(x), start(&m, x)), (Some(b), 0), "a start before 0 is taken as 0");
    m.move_clip(x, c, 48_000).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip_track(x), Some(c), "a stereo clip may sit on a mono track, as in Audition");
    let v = m.add_video_track(None).unwrap_or_else(|e| panic!("{e}"));
    assert!(m.move_clip(x, v, 0).is_err(), "audio does not go on a video track");
    if let Some(clip) = m.session.find_clip_mut(x) {
        clip.time_locked = true;
    }
    m.move_clip(x, a, 96_000).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((m.clip_track(x), start(&m, x)), (Some(a), 48_000), "locked in time: the track changes, the start does not");
}

#[test]
fn ripple_delete_of_a_clip_pulls_the_later_clips_left() {
    let (mut m, _, [x, y]) = session();
    assert_eq!(m.ripple_delete_clips(&[x]), 1);
    assert!(m.clip(x).is_none());
    assert_eq!(start(&m, y), 48_000, "2 s less the 1 s clip");
}

#[test]
fn ripple_delete_of_a_time_selection_splits_cuts_and_closes_the_gap() {
    let (mut m, [a, ..], [x, y]) = session();
    // 0.5 s to 2.5 s: the second half of X, the gap and the first half of Y.
    let n = m.ripple_delete_time(&[a], 24_000, 120_000, None).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(n, 2);
    let clips: Vec<(i64, i64)> = m.session.track(a).map(|t| t.clips().iter().map(|c| (c.start, c.length)).collect()).unwrap_or_default();
    assert_eq!(clips, vec![(0, 24_000), (24_000, 24_000)], "half of X, then the rest of Y right after it");
    assert_eq!(start(&m, x), 0);
    assert!(m.clip(y).is_none() || m.clip(y).is_some_and(|c| c.length == 24_000));
    assert!(m.ripple_delete_time(&[a], 10, 10, None).is_err(), "no selection");
}

#[test]
fn copy_and_paste_keep_the_layout_with_new_ids() {
    let (mut m, [a, b, _], [x, y]) = session();
    let clip = m.copy_clips(&[y, x]);
    assert_eq!(clip.iter().map(|(t, c)| (*t, c.start)).collect::<Vec<_>>(), vec![(0, 0), (0, 96_000)]);
    let made = m.paste_clips(&clip, b, 48_000).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(made.len(), 2);
    assert!(!made.contains(&x) && !made.contains(&y));
    let on_b: Vec<i64> = m.session.track(b).map(|t| t.clips().iter().map(|c| c.start).collect()).unwrap_or_default();
    assert_eq!(on_b, vec![48_000, 144_000]);
    assert!(m.paste_clips(&[], a, 0).is_err(), "an empty clipboard");
}

#[test]
fn a_duplicated_track_sits_below_with_copies_and_empty_tracks_go() {
    let (mut m, [a, b, c], _) = session();
    m.set_volume_db(a, -6.0).unwrap_or_else(|e| panic!("{e}"));
    let d = m.duplicate_track(a).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.session.track_index(d), m.session.track_index(a).map(|i| i + 1));
    let t = m.session.track(d).unwrap_or_else(|| panic!("the copy"));
    assert_eq!((t.clips().len(), t.mixer.volume_db), (2, -6.0));
    assert!(t.name.ends_with("Copy"), "{}", t.name);
    assert_eq!(m.delete_empty_tracks(), 2);
    assert!(m.session.track(b).is_none() && m.session.track(c).is_none());
    assert!(m.session.track(a).is_some() && m.session.track(d).is_some());
}

#[test]
fn split_all_cuts_every_clip_under_the_playhead() {
    let (mut m, [_, b, _], [x, _]) = session();
    let copied = m.copy_clips(&[x]);
    m.paste_clips(&copied, b, 0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.split_all_at(24_000), 2);
    assert_eq!(m.split_all_at(0), 0, "an edge is not inside a clip");
    assert_eq!(m.clip_count(), 5);
}

#[test]
fn groups_form_dissolve_and_lose_a_member() {
    let (mut m, [_, b, _], [x, y]) = session();
    assert!(m.group_clips(&[x]).is_err(), "one clip is not a group");
    m.group_clips(&[x, y]).unwrap_or_else(|e| panic!("{e}"));
    let mut g = m.group_members(x);
    g.sort();
    let mut want = vec![x, y];
    want.sort();
    assert_eq!(g, want);
    m.remove_from_group(x);
    assert_eq!((m.group_members(x), m.group_members(y)), (vec![x], vec![y]), "a group of one is no group");
    let z = m.add_clip_buffer(b, "Z", "z.wav", tone(0.5, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
    m.group_clips(&[x, y, z]).unwrap_or_else(|e| panic!("{e}"));
    m.ungroup_clips(&[z]);
    assert_eq!(m.group_members(x), vec![x]);
}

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
