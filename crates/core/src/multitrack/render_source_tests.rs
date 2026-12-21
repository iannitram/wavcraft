//! Unit tests for master rendering/downmixing and source-audio replacement / WAV roundtrip.

use soundcraft_model::{BitDepthSetting, ChannelFormat};

use super::session_tests::{dc, tone, two_tracks};
use super::{ModelBuffer, Multitrack};

#[test]
fn master_volume_and_mute_apply_in_a_render() {
    let db = |d: f32| 10.0_f32.powf(d / 20.0);
    let (mut m, a, _) = two_tracks();
    m.add_clip_buffer(a, "dc", "dc.wav", dc(48_000, 1000, 2, 0.5), 0.0).unwrap_or_else(|e| panic!("{e}"));
    let r = crate::mtplay::render(&m, 0, 100);
    assert!((r[0][10] - 0.5).abs() < 1e-6 && (r[1][10] - 0.5).abs() < 1e-6, "{:?}", (r[0][10], r[1][10]));
    m.set_master_volume_db(-6.0).unwrap_or_else(|e| panic!("{e}"));
    let g = db(-6.0) * 0.5;
    assert!((crate::mtplay::render(&m, 0, 100)[0][10] - g).abs() < 1e-6, "master -6 dB");
    m.set_volume_db(a, -6.0).unwrap_or_else(|e| panic!("{e}"));
    assert!((crate::mtplay::render(&m, 0, 100)[0][10] - g * db(-6.0)).abs() < 1e-6, "track and master faders multiply");
}

#[test]
fn master_mute_silences_a_render() {
    let (mut m, a, _) = two_tracks();
    m.add_clip_buffer(a, "dc", "dc.wav", dc(48_000, 1000, 2, 0.5), 0.0).unwrap_or_else(|e| panic!("{e}"));
    m.set_master_mute(true).unwrap_or_else(|e| panic!("{e}"));
    assert!(crate::mtplay::render(&m, 0, 100).iter().flatten().all(|&sample| sample == 0.0));
    assert_eq!(m.session.master().map(|t| t.mixer.volume_db), Some(0.0));
}

#[test]
fn a_five_one_track_downmixes_into_a_stereo_master_and_stays_six_in_a_five_one_session() {
    let mut buf = dc(48_000, 100, 6, 0.0);
    buf.channels[2] = vec![1.0; 100];
    let k = std::f32::consts::FRAC_1_SQRT_2;
    let mut st = Multitrack::new("S", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let t = st.add_track(Some("Surround"), 6).unwrap_or_else(|e| panic!("{e}"));
    st.add_clip_buffer(t, "x", "x", buf.clone(), 0.0).unwrap_or_else(|e| panic!("{e}"));
    let r = crate::mtplay::render(&st, 0, 10);
    assert_eq!(r.len(), 2, "a stereo master");
    assert!((r[0][5] - k).abs() < 1e-6 && (r[1][5] - k).abs() < 1e-6, "the centre is -3 dB in both");
    let mut five = Multitrack::new_with_master("F", 48_000, BitDepthSetting::Int24, ChannelFormat::Surround51).unwrap_or_else(|e| panic!("{e}"));
    let t5 = five.add_track(None, 6).unwrap_or_else(|e| panic!("{e}"));
    five.add_clip_buffer(t5, "x", "x", buf, 0.0).unwrap_or_else(|e| panic!("{e}"));
    let r = crate::mtplay::render(&five, 0, 10);
    assert_eq!(r.len(), 6, "a 5.1 master");
    assert!((r[2][5] - 1.0).abs() < 1e-6 && r[0][5].abs() < 1e-6, "the centre stays on the centre channel");
}

#[test]
fn replacing_a_source_keeps_clip_starts_and_trims_to_the_new_length() {
    let (mut m, a, b) = two_tracks();
    let c1 = m.add_clip_buffer(a, "Tone", "tone.wav", tone(48_000, 2.0, 2), 1.5).unwrap_or_else(|e| panic!("{e}"));
    m.add_clip_buffer(b, "Other", "o.wav", tone(48_000, 1.0, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
    let (id, src) = m.clip_source(a, 1).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(id, c1);
    assert!(m.clip_source(a, 2).is_err() && m.clip_source(a, 0).is_err());
    let mut audio = m.source_buffer(src).unwrap_or_else(|e| panic!("{e}"));
    for ch in &mut audio.channels {
        ch.drain(0..48_000);
    }
    audio.channels[0][0] = 0.75;
    let ch = m.replace_source_audio(src, audio).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((ch.old_frames, ch.new_frames, ch.trimmed, ch.removed), (96_000, 48_000, 1, 0));
    let c = &m.session.track(a).unwrap_or_else(|| panic!("track")).clips()[0];
    assert_eq!((c.start, c.length), (72_000, 48_000), "the start stays, the length is cut to the new source");
    assert_eq!(m.session.source(src).map(|s| s.frames), Some(48_000));
    assert_eq!(m.source_buffer(src).map(|b| (b.frames(), b.channels[0][0])), Ok((48_000, 0.75)));
    assert_eq!(m.clip_count(), 2, "the other source is untouched");
    let mut longer = m.source_buffer(src).unwrap_or_else(|e| panic!("{e}"));
    for ch in &mut longer.channels {
        ch.extend(std::iter::repeat_n(0.0, 96_000));
    }
    let ch = m.replace_source_audio(src, longer).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((ch.trimmed, ch.removed), (0, 0));
    assert_eq!(m.session.track(a).map(|t| t.clips()[0].length), Some(48_000), "growing never lengthens a clip");
}

#[test]
fn a_clip_whose_offset_is_past_the_new_end_is_removed_and_bad_audio_is_refused() {
    let (mut m, a, _) = two_tracks();
    m.add_clip_buffer(a, "Tone", "tone.wav", tone(48_000, 1.0, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
    let (_, src) = m.clip_source(a, 1).unwrap_or_else(|e| panic!("{e}"));
    if let Some(c) = m.session.track_mut(a).and_then(|t| t.playlist_mut()).and_then(|p| p.clips.first_mut()) {
        c.content = soundcraft_model::ClipContent::Audio { source: src, offset: 24_000 };
        c.length = 24_000;
    }
    assert!(m.replace_source_audio(src, tone(44_100, 0.2, 2)).is_err(), "wrong rate");
    assert!(m.replace_source_audio(src, tone(48_000, 0.2, 1)).is_err(), "wrong channel count");
    assert!(m.replace_source_audio(src, ModelBuffer { sample_rate: 48_000, channels: vec![vec![], vec![]] }).is_err(), "empty");
    let ch = m.replace_source_audio(src, tone(48_000, 0.25, 2)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((ch.removed, m.clip_count()), (1, 0));
}

#[test]
fn the_source_wav_is_float_exact() {
    let (mut m, a, _) = two_tracks();
    m.add_clip_buffer(a, "Tone", "tone.wav", tone(48_000, 0.1, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
    let (_, src) = m.clip_source(a, 1).unwrap_or_else(|e| panic!("{e}"));
    let bytes = m.source_wav(src).unwrap_or_else(|e| panic!("{e}"));
    let (_, back) = soundcraft_audio_io::decode(&bytes, Some("wav")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(Some(&back), m.session.pool.get(src).map(|a| &a.buffer));
    assert_eq!(m.source_name(src), "Tone");
}

#[test]
fn the_state_line_names_tracks_and_clips() {
    let (mut m, a, _) = two_tracks();
    m.add_clip_buffer(a, "Tone", "tone.wav", tone(48_000, 1.0, 2), 2.0).unwrap_or_else(|e| panic!("{e}"));
    let v: serde_json::Value = serde_json::from_str(&m.state_json()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((v["rate"].as_u64(), v["bits"].as_u64(), v["tracks"].as_array().map(Vec::len)), (Some(48_000), Some(24), Some(2)));
    assert_eq!(v["tracks"][0]["clips"][0]["start"].as_f64(), Some(2.0));
    assert_eq!(v["end"].as_f64(), Some(3.0));
}
