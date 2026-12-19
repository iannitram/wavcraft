use std::path::Path;
use std::sync::atomic::AtomicBool;

use soundcraft_audio_io::AudioBuffer as ModelBuffer;
use soundcraft_model::{BitDepthSetting, ClipId};

use super::*;
use crate::multitrack::Multitrack;

const RATE: u32 = 48_000;

fn sine(hz: f32, amp: f32, secs: f32, ch: usize) -> ModelBuffer {
    let n = (RATE as f32 * secs) as usize;
    let one: Vec<f32> = (0..n).map(|i| amp * (2.0 * std::f32::consts::PI * hz * i as f32 / RATE as f32).sin()).collect();
    ModelBuffer { sample_rate: RATE, channels: vec![one; ch] }
}

fn scratch(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("wavcraft-mix-{tag}-{}-{}", std::process::id(), crate::random::hex(4).unwrap_or_default()));
    std::fs::create_dir_all(&d).unwrap_or_else(|e| panic!("{e}"));
    d
}

fn render(mt: &Multitrack, opts: &MixdownOptions, dir: &Path) -> Vec<Vec<f32>> {
    let st = mixdown(&mt.session, opts, Some(dir), &mut |_| {}, &AtomicBool::new(false)).unwrap_or_else(|e| panic!("{e}"));
    let b = st.to_audio_buffer().unwrap_or_else(|e| panic!("{e}"));
    b.channels
}

/// Two stereo tracks, a 440 Hz and a 660 Hz tone at 0.25 each, both from 0 to 1 s.
fn two_tones() -> (Multitrack, Vec<ClipId>) {
    let mut m = Multitrack::new("T", RATE, BitDepthSetting::Float32).unwrap_or_else(|e| panic!("{e}"));
    let a = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    let b = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    let c1 = m.add_clip_buffer(a, "A", "a.wav", sine(440.0, 0.25, 1.0, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
    let c2 = m.add_clip_buffer(b, "B", "b.wav", sine(660.0, 0.25, 1.0, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
    (m, vec![c1, c2])
}

fn peak(ch: &[f32]) -> f32 {
    ch.iter().fold(0.0, |m, x| m.max(x.abs()))
}

#[test]
fn two_tracks_with_known_tones_mix_to_the_sum() {
    let (m, ids) = two_tones();
    let d = scratch("sum");
    let both = render(&m, &MixdownOptions::default(), &d);
    let a = render(&m, &MixdownOptions { only_clips: Some(vec![ids[0]]), normalize_db: None, range: None, ..MixdownOptions::default() }, &d);
    let b = render(&m, &MixdownOptions { only_clips: Some(vec![ids[1]]), normalize_db: None, range: None, ..MixdownOptions::default() }, &d);
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(both.len(), 2);
    assert_eq!(both[0].len(), RATE as usize);
    assert!((peak(&a[0]) - 0.25).abs() < 0.03, "a 0.25 tone alone stays near 0.25, got {}", peak(&a[0]));
    let worst = (0..both[0].len()).map(|i| (both[0][i] - (a[0][i] + b[0][i])).abs()).fold(0.0, f32::max);
    assert!(worst < 1e-4, "the mix is the sum of the two tracks, worst error {worst}");
    assert!(peak(&both[0]) > peak(&a[0]) * 1.2, "the sum is louder than one track");
}

#[test]
fn only_the_selected_clips_are_mixed() {
    let (m, ids) = two_tones();
    let d = scratch("sel");
    let only_a = render(&m, &MixdownOptions { only_clips: Some(vec![ids[0]]), normalize_db: None, range: None, ..MixdownOptions::default() }, &d);
    let none = mixdown(
        &m.session,
        &MixdownOptions { only_clips: Some(vec![]), normalize_db: None, range: None, ..MixdownOptions::default() },
        Some(&d),
        &mut |_| {},
        &AtomicBool::new(false),
    );
    let _ = std::fs::remove_dir_all(&d);
    let t440 = sine(440.0, 0.25, 1.0, 1).channels[0].clone();
    let t660 = sine(660.0, 0.25, 1.0, 1).channels[0].clone();
    let dot = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(a, b)| a * b).sum::<f32>();
    assert!(dot(&only_a[0], &t440) > 100.0 * dot(&only_a[0], &t660).abs(), "the 440 Hz track is there and the 660 Hz track is not");
    assert!(none.is_err(), "an empty selection is refused");
}

#[test]
fn normalize_hits_the_target_peak() {
    let (m, _) = two_tones();
    let d = scratch("norm");
    let out = render(&m, &MixdownOptions { only_clips: None, normalize_db: Some(-1.0), range: None, ..MixdownOptions::default() }, &d);
    let _ = std::fs::remove_dir_all(&d);
    let want = 10f32.powf(-1.0 / 20.0);
    let got = out.iter().map(|c| peak(c)).fold(0.0, f32::max);
    assert!((got - want).abs() < 1e-4, "peak {got}, wanted {want}");
    assert!(
        mixdown(
            &m.session,
            &MixdownOptions { only_clips: None, normalize_db: Some(3.0), range: None, ..MixdownOptions::default() },
            None,
            &mut |_| {},
            &AtomicBool::new(false)
        )
        .is_err()
    );
}

#[test]
fn an_empty_session_has_nothing_to_mix() {
    let m = Multitrack::new("E", RATE, BitDepthSetting::Float32).unwrap_or_else(|e| panic!("{e}"));
    assert!(mixdown(&m.session, &MixdownOptions::default(), None, &mut |_| {}, &AtomicBool::new(false)).is_err());
}

#[test]
fn a_time_selection_mixes_only_that_stretch() {
    let (m, _) = two_tones();
    let d = scratch("range");
    let part = render(&m, &MixdownOptions { range: Some((12_000, 36_000)), ..Default::default() }, &d);
    let whole = render(&m, &MixdownOptions::default(), &d);
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(part[0].len(), 24_000);
    let worst = (0..24_000).map(|i| (part[0][i] - whole[0][i + 12_000]).abs()).fold(0.0, f32::max);
    assert!(worst < 1e-5, "the stretch is the same audio as in the whole mix, worst error {worst}");
    let bad = MixdownOptions { range: Some((5, 5)), ..Default::default() };
    assert!(mixdown(&m.session, &bad, None, &mut |_| {}, &AtomicBool::new(false)).is_err(), "an empty range is refused");
}

#[test]
fn a_bounce_renders_in_memory_from_where_the_mix_starts() {
    let (m, ids) = two_tones();
    let (planes, at) = render_to_buffer(&m.session, &MixdownOptions { only_clips: Some(vec![ids[0]]), ..Default::default() }, u64::MAX)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((planes.len(), planes[0].len(), at), (2, RATE as usize, 0));
    assert!((peak(&planes[0]) - 0.25).abs() < 0.03, "{}", peak(&planes[0]));
    let (_, at) = render_to_buffer(&m.session, &MixdownOptions { range: Some((4_800, 9_600)), ..Default::default() }, u64::MAX)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(at, 4_800);
    assert!(render_to_buffer(&m.session, &MixdownOptions::default(), 100).is_err(), "too long for the limit");
}
