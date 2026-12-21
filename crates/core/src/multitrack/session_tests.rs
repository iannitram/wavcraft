//! Unit tests for session creation, video tracks, audio track management, mixer strip, and JSON state.

use soundcraft_model::{BitDepthSetting, Session, TrackId, TrackKind};

use super::{ModelBuffer, MtError, Multitrack, VideoMeta, bit_depth_from_bits, bits_of};

/// Generate a sine-wave test buffer of `secs` duration and `ch` channels at `rate`.
pub(super) fn tone(rate: u32, secs: f32, ch: usize) -> ModelBuffer {
    let n = (rate as f32 * secs) as usize;
    ModelBuffer { sample_rate: rate, channels: (0..ch).map(|_| (0..n).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()).collect() }
}

/// Build a 48 kHz 24-bit test session with one stereo ("Audio 1") and one mono ("Voice") track.
pub(super) fn two_tracks() -> (Multitrack, TrackId, TrackId) {
    let mut m = Multitrack::new("Demo", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let a = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    let b = m.add_track(Some("Voice"), 1).unwrap_or_else(|e| panic!("{e}"));
    (m, a, b)
}

/// Generate a constant-amplitude DC buffer for level/render tests.
pub(super) fn dc(rate: u32, frames: usize, ch: usize, v: f32) -> ModelBuffer {
    ModelBuffer { sample_rate: rate, channels: vec![vec![v; frames]; ch] }
}

/// Build stub video metadata of `duration` seconds.
fn meta(duration: f64) -> VideoMeta {
    VideoMeta { width: 160, height: 96, fps: 24.0, duration, codec: "h264".into() }
}

pub(super) trait ErrText {
    /// Extract the error text from a `Result<T, MtError>`, or empty string on `Ok`.
    fn unwrap_or_default_err(self) -> String;
}

impl<T> ErrText for Result<T, MtError> {
    /// Extract the error text from a `Result<T, MtError>`, or empty string on `Ok`.
    fn unwrap_or_default_err(self) -> String {
        self.err().map(|e| e.0).unwrap_or_default()
    }
}

#[test]
fn a_video_track_holds_a_movie_and_maps_session_time_to_movie_time() {
    let mut m = Multitrack::new("V", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let a = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    let v = m.add_video_track(None).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.session.track(v).map(|t| t.kind), Some(TrackKind::Video));
    assert_eq!(m.find_track("video"), Ok(v));
    assert!(m.add_clip_video(a, "/x/c.mp4", &meta(2.0), 1.0).is_err(), "not on an audio track");
    assert!(!m.has_video());
    m.add_clip_video(v, "/x/c.mp4", &meta(2.0), 1.0).unwrap_or_else(|e| panic!("{e}"));
    assert!(m.has_video());
    assert_eq!(m.clip_count(), 1);
    assert_eq!(m.video_at(0.5), None, "before the clip");
    assert_eq!(m.video_at(-1.0), None);
    let at = |s: f64| m.video_at(s).map(|x| (x.path, x.movie_secs));
    assert_eq!(at(1.0), Some(("/x/c.mp4".into(), 0.0)));
    assert_eq!(at(1.5), Some(("/x/c.mp4".into(), 0.5)));
    assert_eq!(at(2.9), Some(("/x/c.mp4".into(), 1.9)));
    assert_eq!(at(3.0), None, "the clip ends at 3.0 s");
    let json = m.state_json();
    assert!(json.contains("\"kind\":\"video\""), "{json}");
}

#[test]
fn a_trimmed_video_clip_counts_its_offset_and_a_muted_track_shows_nothing() {
    let mut m = Multitrack::new("V", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let v = m.add_video_track(Some("Pic")).unwrap_or_else(|e| panic!("{e}"));
    let id = m.add_clip_video(v, "/x/c.mp4", &meta(2.0), 4.0).unwrap_or_else(|e| panic!("{e}"));
    if let Some(c) = m.session.track_mut(v).and_then(|t| t.playlist_mut()).and_then(|p| p.clips.iter_mut().find(|c| c.id == id)) {
        c.trim_start_to(c.start + 48_000);
    }
    assert_eq!(m.video_at(4.5), None, "the trimmed-off head");
    let shot = m.video_at(5.5).unwrap_or_else(|| panic!("a picture"));
    assert!((shot.movie_secs - 1.5).abs() < 1e-9, "{}", shot.movie_secs);
    m.set_mute(v, true).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.video_at(5.5), None);
}

#[test]
fn a_session_is_made_with_its_name_rate_and_depth() {
    let m = Multitrack::new("  Mix  ", 44_100, BitDepthSetting::Float32).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((m.name(), m.rate(), bits_of(m.session.bit_depth)), ("Mix", 44_100, 32));
    assert_eq!((m.track_count(), m.clip_count()), (0, 0));
    assert!(Multitrack::new("", 48_000, BitDepthSetting::Int24).is_err());
    assert!(Multitrack::new("x", 100, BitDepthSetting::Int24).is_err());
    assert_eq!(bit_depth_from_bits(20), None);
}

#[test]
fn tracks_are_added_found_renamed_and_removed() {
    let (mut m, a, b) = two_tracks();
    assert_eq!(m.track_count(), 2);
    assert_eq!(m.session.track(a).map(|t| t.name.as_str()), Some("Audio 1"));
    assert_eq!(m.find_track("voice"), Ok(b));
    assert_eq!(m.find_track("#1"), Ok(a));
    assert_eq!(m.find_track("2"), Ok(b));
    assert!(m.find_track("nope").is_err());
    assert!(m.add_track(Some("VOICE"), 1).is_err(), "names are unique");
    assert!(m.add_track(None, 3).is_err());
    m.rename_track(a, "Music").unwrap_or_else(|e| panic!("{e}"));
    assert!(m.rename_track(a, "voice").is_err());
    assert!(m.rename_track(a, " ").is_err());
    assert_eq!(m.find_track("music"), Ok(a));
    m.remove_track(a).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((m.track_count(), m.find_track("Music").is_err()), (1, true));
    assert!(m.remove_track(a).is_err());
}

#[test]
fn mute_solo_and_volume_are_kept_on_the_track() {
    let (mut m, a, _) = two_tracks();
    m.set_mute(a, true).unwrap_or_else(|e| panic!("{e}"));
    m.set_solo(a, true).unwrap_or_else(|e| panic!("{e}"));
    m.set_volume_db(a, -6.0).unwrap_or_else(|e| panic!("{e}"));
    let t = m.session.track(a).unwrap_or_else(|| panic!("track"));
    assert_eq!((t.mixer.mute, t.mixer.solo, t.mixer.volume_db), (true, true, -6.0));
    m.set_volume_db(a, 99.0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.session.track(a).map(|t| t.mixer.volume_db), Some(12.0));
    assert!(m.set_volume_db(a, f32::NAN).is_err());
}

#[test]
fn the_session_round_trips_through_the_models_own_json() {
    let (mut m, a, b) = two_tracks();
    m.add_clip_buffer(a, "Tone", "tone.wav", tone(48_000, 1.0, 2), 2.0).unwrap_or_else(|e| panic!("{e}"));
    m.add_clip_buffer(b, "Voice", "voice.wav", tone(48_000, 0.5, 1), 0.25).unwrap_or_else(|e| panic!("{e}"));
    m.set_mute(b, true).unwrap_or_else(|e| panic!("{e}"));
    let text = m.to_json().unwrap_or_else(|e| panic!("{e}"));
    let back = Session::from_json(&text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((back.name.as_str(), back.sample_rate, back.bit_depth), ("Demo", m.session.sample_rate, BitDepthSetting::Int24));
    assert_eq!(back.tracks, m.session.tracks);
    assert_eq!(back.sources, m.session.sources);
    assert!(back.pool.is_empty(), "the audio is not in the session file");
}
