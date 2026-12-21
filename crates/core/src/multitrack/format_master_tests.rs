//! Unit tests for mono/stereo/5.1 track channel formats, channel fitting, and master format settings.

use soundcraft_model::{BitDepthSetting, ChannelFormat, Session, TrackId, TrackKind};

use super::session_tests::{ErrText, tone, two_tracks};
use super::{ModelBuffer, Multitrack, fit_channels, parse_track_format};

#[test]
fn a_track_is_made_in_mono_stereo_or_5_1() {
    let mut m = Multitrack::new("F", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let ids: Vec<TrackId> = ["mono", "Stereo", "5.1"]
        .iter()
        .map(|f| m.add_track_format(None, parse_track_format(f).unwrap_or_else(|e| panic!("{e}"))).unwrap_or_else(|e| panic!("{e}")))
        .collect();
    let got: Vec<(ChannelFormat, usize)> = ids.iter().filter_map(|i| m.session.track(*i)).map(|t| (t.format, t.channels())).collect();
    assert_eq!(got, vec![(ChannelFormat::Mono, 1), (ChannelFormat::Stereo, 2), (ChannelFormat::Surround51, 6)]);
    assert!(parse_track_format("7.1").is_err());
    assert!(m.add_track_format(None, ChannelFormat::Surround71).is_err());
    let v: serde_json::Value = serde_json::from_str(&m.state_json()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v["tracks"][2]["format"], "5.1");
    assert_eq!(v["tracks"][0]["format"], "Mono");
}

#[test]
fn a_clip_of_the_same_channel_count_goes_on_as_it_is() {
    let mut m = Multitrack::new("F", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let t = m.add_track_format(Some("Sur"), ChannelFormat::Surround51).unwrap_or_else(|e| panic!("{e}"));
    m.add_clip_buffer(t, "s", "s.wav", tone(48_000, 0.1, 6), 0.0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.session.sources[0].channels, 6);
}

#[test]
fn mono_into_stereo_is_duplicated_and_stereo_into_mono_averaged() {
    let mono = ModelBuffer { sample_rate: 48_000, channels: vec![vec![0.5, -0.25]] };
    let st = fit_channels(mono, ChannelFormat::Stereo).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(st.channels, vec![vec![0.5, -0.25], vec![0.5, -0.25]]);
    let back = fit_channels(ModelBuffer { sample_rate: 48_000, channels: vec![vec![1.0, 0.5], vec![0.0, 0.5]] }, ChannelFormat::Mono)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(back.channels, vec![vec![0.5, 0.5]]);
    let (mut m, a, b) = two_tracks();
    m.add_clip_buffer(a, "m", "m", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
    m.add_clip_buffer(b, "s", "s", tone(48_000, 0.1, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.session.sources.iter().map(|s| s.channels).collect::<Vec<_>>(), vec![2, 1]);
}

#[test]
fn a_clip_that_does_not_fit_the_track_is_refused_with_a_message() {
    let mut m = Multitrack::new("F", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let sur = m.add_track_format(Some("Sur"), ChannelFormat::Surround51).unwrap_or_else(|e| panic!("{e}"));
    let mono = m.add_track_format(Some("Mon"), ChannelFormat::Mono).unwrap_or_else(|e| panic!("{e}"));
    let e1 = m.add_clip_buffer(sur, "x", "x", tone(48_000, 0.1, 2), 0.0).unwrap_or_default_err();
    assert!(e1.contains("2-channel") && e1.contains("5.1"), "{e1}");
    let e2 = m.add_clip_buffer(mono, "x", "x", tone(48_000, 0.1, 6), 0.0).unwrap_or_default_err();
    assert!(e2.contains("6-channel") && e2.contains("Mono"), "{e2}");
    assert!(m.add_clip_buffer(sur, "x", "x", tone(48_000, 0.1, 1), 0.0).is_err());
    assert_eq!((m.clip_count(), m.session.sources.len(), m.session.pool.len()), (0, 0, 0), "refusals leave nothing behind");
}

#[test]
fn a_format_changes_only_on_a_track_without_clips() {
    let (mut m, a, _) = two_tracks();
    m.set_track_format(a, ChannelFormat::Mono).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.session.track(a).map(|t| t.format), Some(ChannelFormat::Mono));
    m.add_clip_buffer(a, "c", "c", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
    let e = m.set_track_format(a, ChannelFormat::Surround51).unwrap_or_default_err();
    assert!(e.contains("1 clip"), "{e}");
    assert_eq!(m.session.track(a).map(|t| t.format), Some(ChannelFormat::Mono));
    assert!(m.set_track_format(a, ChannelFormat::Quad).is_err());
    assert!(m.set_track_format(TrackId(999), ChannelFormat::Mono).is_err());
}

#[test]
fn a_session_has_a_master_with_the_chosen_format() {
    let m = Multitrack::new("A", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.master_format(), ChannelFormat::Stereo);
    assert_eq!(m.session.tracks.iter().filter(|t| t.kind == TrackKind::Master).count(), 1, "one master, not two");
    let m = Multitrack::new_with_master("B", 48_000, BitDepthSetting::Int24, ChannelFormat::Surround51).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((m.master_format(), m.session.main_format()), (ChannelFormat::Surround51, ChannelFormat::Surround51));
    assert_eq!(m.track_count(), 0, "the master is not an audio track");
    assert!(Multitrack::new_with_master("C", 48_000, BitDepthSetting::Int24, ChannelFormat::Quad).is_err());
    let v: serde_json::Value = serde_json::from_str(&m.state_json()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((v["master"]["format"].as_str(), v["master"]["channels"].as_u64()), (Some("5.1"), Some(6)));
}

#[test]
fn the_masters_settings_survive_the_models_json() {
    let mut m = Multitrack::new_with_master("B", 48_000, BitDepthSetting::Int24, ChannelFormat::Surround51).unwrap_or_else(|e| panic!("{e}"));
    m.set_master_volume_db(-6.0).unwrap_or_else(|e| panic!("{e}"));
    m.set_master_mute(true).unwrap_or_else(|e| panic!("{e}"));
    let back = Session::from_json(&m.to_json().unwrap_or_else(|e| panic!("{e}"))).unwrap_or_else(|e| panic!("{e}"));
    let t = back.master().unwrap_or_else(|| panic!("master"));
    assert_eq!((t.format, t.mixer.volume_db, t.mixer.mute, back.main_format()), (ChannelFormat::Surround51, -6.0, true, ChannelFormat::Surround51));
    assert!(m.set_master_volume_db(f32::NAN).is_err());
}

#[test]
fn a_five_one_track_is_made_beside_any_master() {
    // A 5.1 track is allowed in a stereo session too (main's per-track formats, #333): the
    // stereo master folds it down. The track's own format is 5.1 either way.
    let mut st = Multitrack::new("S", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let t = st.add_track(Some("Surround"), 6).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(st.session.track(t).map(|t| t.channels()), Some(6));
    let mut m = Multitrack::new_with_master("M", 48_000, BitDepthSetting::Int24, ChannelFormat::Surround51).unwrap_or_else(|e| panic!("{e}"));
    let t = m.add_track(Some("Surround"), 6).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.session.track(t).map(|t| t.channels()), Some(6));
    assert_eq!(m.track_ids(), vec![t]);
    assert!(m.add_track(None, 3).is_err());
}
