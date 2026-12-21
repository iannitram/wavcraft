//! Unit tests for clip properties, clip tempo metadata, and clip import from buffers/files/documents.

use soundcraft_model::{ClipId, TrackId};

use super::session_tests::{tone, two_tracks};
use super::{ClipProps, ClipTempo, ModelBuffer};
use crate::Document;

#[test]
fn clip_properties_round_trip_in_the_model() {
    let (mut m, a, _) = two_tracks();
    let id = m.add_clip_buffer(a, "Loop", "loop.wav", tone(48_000, 1.0, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip_at_index(a, 0), Ok(id));
    assert!(m.clip_at_index(a, 1).is_err());
    assert_eq!(m.clip_tempo(id), ClipTempo::default());
    let p = ClipProps {
        name: Some(" Drum Loop ".into()),
        gain_db: Some(-3.5),
        bpm: Some(Some(96.0)),
        beats: Some(Some(4.0)),
        key: Some(Some("A minor".into())),
    };
    m.set_clip_props(a, id, &p).unwrap_or_else(|e| panic!("{e}"));
    let c = m.session.track(a).and_then(|t| t.clips().iter().find(|c| c.id == id)).unwrap_or_else(|| panic!("clip"));
    assert_eq!((c.name.as_str(), c.gain_db), ("Drum Loop", -3.5));
    assert_eq!(m.clip_tempo(id), ClipTempo { bpm: Some(96.0), beats: Some(4.0), key: Some("A minor".into()) });
    // The session is 120 BPM by default: following it would speed the clip up by 1.25.
    assert_eq!(m.follow_ratio(id), Some(120.0 / 96.0));
    let s = m.state_json();
    assert!(s.contains(r#""tempo":96.0"#) && s.contains(r#""beats":4.0"#) && s.contains(r#""gain_db":-3.5"#), "{s}");
    // A partial change keeps the rest; Some(None) clears.
    m.set_clip_props(a, id, &ClipProps { bpm: Some(None), ..Default::default() }).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip_tempo(id).bpm, None);
    assert_eq!(m.clip_tempo(id).beats, Some(4.0));
    assert_eq!(m.follow_ratio(id), None);
}

#[test]
fn bad_clip_properties_are_refused_and_change_nothing() {
    let (mut m, a, _) = two_tracks();
    let id = m.add_clip_buffer(a, "Loop", "loop.wav", tone(48_000, 0.5, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
    for p in [
        ClipProps { name: Some(String::new()), gain_db: Some(-1.0), ..Default::default() },
        ClipProps { gain_db: Some(f32::NAN), ..Default::default() },
        ClipProps { gain_db: Some(80.0), ..Default::default() },
        ClipProps { name: Some("X".into()), bpm: Some(Some(0.0)), ..Default::default() },
        ClipProps { name: Some("X".into()), beats: Some(Some(-2.0)), ..Default::default() },
    ] {
        assert!(m.set_clip_props(a, id, &p).is_err());
    }
    let c = m.session.track(a).and_then(|t| t.clips().iter().find(|c| c.id == id)).unwrap_or_else(|| panic!("clip"));
    assert_eq!((c.name.as_str(), c.gain_db), ("Loop", 0.0));
    assert!(m.set_clip_props(a, ClipId(999_999), &ClipProps::default()).is_err());
}

#[test]
fn removing_a_track_drops_its_clip_metadata() {
    let (mut m, a, _) = two_tracks();
    let id = m.add_clip_buffer(a, "Loop", "loop.wav", tone(48_000, 0.5, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
    m.set_clip_props(a, id, &ClipProps { bpm: Some(Some(100.0)), ..Default::default() }).unwrap_or_else(|e| panic!("{e}"));
    m.remove_track(a).unwrap_or_else(|e| panic!("{e}"));
    assert!(m.tempo_meta.is_empty());
}

#[test]
fn a_clip_lands_on_the_track_at_its_position() {
    let (mut m, a, b) = two_tracks();
    m.add_clip_buffer(a, "Tone", "tone.wav", tone(48_000, 2.0, 2), 1.5).unwrap_or_else(|e| panic!("{e}"));
    m.add_clip_buffer(b, "Short", "short.wav", tone(48_000, 0.5, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip_count(), 2);
    let c = &m.session.track(a).unwrap_or_else(|| panic!("track")).clips()[0];
    assert_eq!((c.start, c.length), (72_000, 96_000));
    assert!((m.end_seconds() - 3.5).abs() < 1e-9);
    assert_eq!(m.session.pool.len(), 2);
}

#[test]
fn clips_resample_on_import_and_refuse_bad_inputs() {
    let (mut m, a, _) = two_tracks();
    // 44.1 kHz audio imported into a 48 kHz session resamples cleanly to 48 kHz.
    m.add_clip_buffer(a, "r44", "r44.wav", tone(44_100, 0.25, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip_count(), 1);
    let src = &m.session.sources[0];
    assert_eq!(src.sample_rate, 48_000);
    assert!((src.frames as i64 - 12_000).abs() <= 2, "expected ~12000 frames at 48 kHz, got {}", src.frames);

    // Invalid rate, negative position, empty buffer, and unknown track are still refused.
    assert!(m.add_clip_buffer(a, "z", "z", ModelBuffer { sample_rate: 0, channels: vec![vec![0.1; 10]] }, 0.0).is_err());
    assert!(m.add_clip_buffer(a, "x", "x", tone(48_000, 0.1, 1), -1.0).is_err());
    assert!(m.add_clip_buffer(a, "x", "x", ModelBuffer { sample_rate: 48_000, channels: vec![vec![]] }, 0.0).is_err());
    assert!(m.add_clip_buffer(TrackId(999), "x", "x", tone(48_000, 0.1, 1), 0.0).is_err());
    assert_eq!(m.clip_count(), 1);
    assert_eq!(m.session.sources.len(), 1, "refused clips leave no extra sources behind");
}

#[test]
fn removing_a_track_drops_its_clips_and_unused_sources() {
    let (mut m, a, b) = two_tracks();
    m.add_clip_buffer(a, "A", "a.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
    m.add_clip_buffer(b, "B", "b.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
    m.remove_track(a).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((m.clip_count(), m.session.sources.len(), m.session.pool.len()), (1, 1, 1));
}

#[test]
fn a_wav_file_and_a_document_import_as_clips() {
    let dir = std::env::temp_dir().join(format!("wavcraft-mt-{}-{}", std::process::id(), crate::random::hex(4).unwrap_or_default()));
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    let path = dir.join("tone.wav");
    let buf = tone(48_000, 0.5, 2);
    let bytes = soundcraft_audio_io::encode(&buf, &soundcraft_audio_io::EncodeOptions::default()).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(&path, bytes).unwrap_or_else(|e| panic!("{e}"));
    let (mut m, a, b) = two_tracks();
    m.add_clip_file(a, &path, 1.0).unwrap_or_else(|e| panic!("{e}"));
    let c = &m.session.track(a).unwrap_or_else(|| panic!("track")).clips()[0];
    assert_eq!((c.name.as_str(), c.start, c.length), ("tone", 48_000, 24_000));
    assert!(m.add_clip_file(a, &dir.join("missing.wav"), 0.0).is_err());
    let doc =
        Document::from_buffer(crate::AudioBuffer { sample_rate: 48_000, channels: tone(48_000, 0.25, 1).channels }).unwrap_or_else(|e| panic!("{e}"));
    m.add_clip_document(b, &doc, 3.0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip_count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}
