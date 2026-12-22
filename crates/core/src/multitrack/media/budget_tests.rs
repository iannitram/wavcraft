//! Opening a session bounds the media it holds in memory and the sample rates it accepts.

use std::path::{Path, PathBuf};

use soundcraft_audio_io::{AudioBuffer, BitDepth, EncodeOptions};
use soundcraft_model::BitDepthSetting;

use crate::multitrack::Multitrack;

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
