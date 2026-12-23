//! Opening a session bounds the media it holds in memory and the sample rates it accepts.

use std::path::{Path, PathBuf};

use soundcraft_audio_io::{AudioBuffer, BitDepth, EncodeOptions, FileFormat};
use soundcraft_model::BitDepthSetting;

use super::convert::read_audio_file_checked;
use crate::multitrack::{MAX_SESSION_MEDIA_SAMPLES, MtError, Multitrack};

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let d = std::env::temp_dir().join(format!("wavcraft-budget-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Scratch(d)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn wav(path: &Path, rate: u32) {
    let audio = AudioBuffer { sample_rate: rate, channels: vec![vec![0.25; 1000]] };
    let opts = EncodeOptions { bit_depth: BitDepth::Float32, ..EncodeOptions::default() };
    std::fs::write(path, soundcraft_audio_io::encode(&audio, &opts).unwrap()).unwrap();
}

/// A saved session named `name` with two 1000-frame mono clips on stereo tracks (2000 samples each).
fn saved(dir: &Path, name: &str) -> PathBuf {
    let mut mt = Multitrack::new("s", 48_000, BitDepthSetting::Float32).unwrap();
    for file in ["one.wav", "two.wav"] {
        wav(&dir.join(file), 48_000);
        let track = mt.add_track(None, 2).unwrap();
        mt.add_clip_file(track, &dir.join(file), 0.0).unwrap();
    }
    let path = dir.join(name);
    mt.save_to(&path).unwrap();
    path
}

#[test]
fn media_over_the_total_opens_offline_and_is_named() {
    let dir = Scratch::new("total");
    for name in ["a.wcsession", "a.sesx"] {
        let path = saved(&dir.0, name);
        let (all, messages) = Multitrack::open_within(&path, 4000).unwrap();
        assert!(messages.is_empty() && all.offline_sources().is_empty(), "{name}: {messages:?}");
        let (some, messages) = Multitrack::open_within(&path, 3999).unwrap();
        assert_eq!(some.offline_sources().len(), 1, "{name}");
        assert_eq!(messages.len(), 1, "{name}: {messages:?}");
        assert!(messages[0].contains("two.wav") && messages[0].contains("does not fit"), "{name}: {messages:?}");
    }
}

/// Guards what was already so: the model (native) and the `.sesx` reader bring a session's rate
/// into range, so no absurd value reaches the media loading.
#[test]
fn an_absurd_session_rate_never_reaches_the_open_session() {
    let dir = Scratch::new("session-rate");
    let native = saved(&dir.0, "b.wcsession");
    let sesx = saved(&dir.0, "b.sesx");
    for hz in [0u32, u32::MAX] {
        let mut json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&native).unwrap()).unwrap();
        json["sample_rate"] = hz.into();
        let bad_native = dir.0.join("bad.wcsession");
        std::fs::write(&bad_native, json.to_string()).unwrap();
        let text = std::fs::read_to_string(&sesx).unwrap();
        assert!(text.contains("sampleRate=\"48000\""));
        let bad_sesx = dir.0.join("bad.sesx");
        std::fs::write(&bad_sesx, text.replacen("sampleRate=\"48000\"", &format!("sampleRate=\"{hz}\""), 1)).unwrap();
        for path in [bad_native, bad_sesx] {
            let (mt, _) = Multitrack::open_from(&path).unwrap();
            assert!((8000..=768_000).contains(&mt.rate()), "{} at {hz} Hz opened at {}", path.display(), mt.rate());
        }
    }
}

#[test]
fn a_media_file_with_an_absurd_rate_opens_offline_and_is_named() {
    let dir = Scratch::new("media-rate");
    for name in ["c.wcsession", "c.sesx"] {
        let path = saved(&dir.0, name);
        wav(&dir.0.join("two.wav"), 10_000_000);
        let (mt, messages) = Multitrack::open_from(&path).unwrap();
        assert_eq!(mt.offline_sources().len(), 1, "{name}: {messages:?}");
        assert!(messages[0].contains("two.wav") && messages[0].contains("10000000 Hz"), "{name}: {messages:?}");
    }
}

#[test]
fn media_too_slow_to_upsample_is_refused_before_resampling() {
    let dir = Scratch::new("upsample");
    for name in ["d.wcsession", "d.sesx"] {
        let path = saved(&dir.0, name);
        wav(&dir.0.join("two.wav"), 1);
        // Room for the good clip only: the refused file must not be charged for.
        let (mt, messages) = Multitrack::open_within(&path, 2000).unwrap();
        assert_eq!(mt.offline_sources().len(), 1, "{name}: {messages:?}");
        assert!(messages[0].contains("two.wav") && messages[0].contains("at 1 Hz is too slow"), "{name}: {messages:?}");
    }
    let mut mt = Multitrack::new("s", 48_000, BitDepthSetting::Float32).unwrap();
    let track = mt.add_track(None, 1).unwrap();
    let file = dir.0.join("slow.wav");
    wav(&file, 249);
    assert!(mt.add_clip_file(track, &file, 0.0).unwrap_err().0.contains("too slow"));
    wav(&file, 250);
    mt.add_clip_file(track, &file, 0.0).unwrap();
}

#[test]
fn audio_read_and_then_discarded_still_uses_the_budget() {
    let dir = Scratch::new("discarded");
    let path = saved(&dir.0, "e.wcsession");
    let longer = AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.25; 1500]] };
    std::fs::write(dir.0.join("one.wav"), soundcraft_audio_io::encode(&longer, &EncodeOptions::default()).unwrap()).unwrap();
    let (mt, messages) = Multitrack::open_within(&path, 4000).unwrap();
    assert_eq!(mt.offline_sources().len(), 2, "{messages:?}");
    assert!(messages[0].contains("has changed") && messages[1].contains("does not fit"), "{messages:?}");
}

#[test]
fn a_compressed_file_that_understates_its_length_is_measured_before_decoding() {
    let dir = Scratch::new("understated");
    let path = dir.0.join("short.flac");
    let audio = AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0; 100_000]] };
    let opts = EncodeOptions { format: FileFormat::Flac, bit_depth: BitDepth::Int16, ..EncodeOptions::default() };
    let mut bytes = soundcraft_audio_io::encode(&audio, &opts).unwrap();
    // STREAMINFO's 36-bit total of samples: the low half of byte 21, then bytes 22 to 25.
    bytes[21] &= 0xf0;
    bytes[22..26].copy_from_slice(&1000u32.to_be_bytes());
    std::fs::write(&path, &bytes).unwrap();
    assert_eq!(soundcraft_audio_io::probe(&bytes, Some("flac")).unwrap().frames, 1000);
    // The header's length is asked about first; once it passes, the counted length, before the
    // audio is decoded.
    let mut seen = Vec::new();
    let refused = read_audio_file_checked(&path, |info, counted| {
        seen.push(info.frames);
        if counted { Err(MtError("no".to_string())) } else { Ok(()) }
    });
    assert!(refused.is_err());
    assert_eq!(seen, [1000, 100_000]);
    // A header that already does not fit costs no counting pass.
    let mut seen = Vec::new();
    let refused = read_audio_file_checked(&path, |info, _| {
        seen.push(info.frames);
        Err(MtError("no".to_string()))
    });
    assert!(refused.is_err());
    assert_eq!(seen, [1000]);
}

#[test]
fn a_session_may_hold_three_hours_of_48_khz_stereo() {
    const { assert!(MAX_SESSION_MEDIA_SAMPLES >= 3 * 3600 * 48_000 * 2) };
}
