//! Ramp oracle streaming, chained Ogg Vorbis, real MP3 decode, and open cancellation tests.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use soundcraft_audio_io::{FileFormat, SampleFormat};
use wavcraft_core::io::{OpenError, open};
use wavcraft_testkit::{KitOptions, RAMP, TONE_FLAC, TONES, ramp_value, write_kit};

use super::{TempDir, opts, stream};

/// Test 9: the ramp file streams in as its formula.
#[test]
fn the_ramp_streams_in_as_its_oracle() {
    let kit = TempDir::new("ramp");
    let root = TempDir::new("ramp-sessions");
    write_kit(&kit.0, &KitOptions::default()).unwrap();
    let doc = stream(&kit.0.join(RAMP), &root.0).unwrap();
    assert_eq!((doc.len_frames(), doc.channel_count()), (480_000, 1));
    assert_eq!(doc.source().sample_format, SampleFormat::Int16);
    // 64 K-frame blocks: 7 full and one of the rest.
    assert_eq!(doc.piece_count(0), 8);
    let mut out = vec![0.0f32; 4_097];
    let mut at = 0u64;
    while at < doc.len_frames() {
        let n = doc.read(0, at, &mut out).unwrap();
        for (i, v) in out[..n].iter().enumerate() {
            assert_eq!(*v * 32_768.0, ramp_value(at + i as u64) as f32, "frame {}", at + i as u64);
        }
        at += n as u64;
    }
}

#[test]
fn chained_ogg_opens_every_stream() {
    let input = TempDir::new("chained-ogg");
    let sessions = TempDir::new("chained-ogg-sessions");
    let path = input.0.join("chained-two-streams-8k-mono.ogg");
    std::fs::write(&path, include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/chained-two-streams-8k-mono.ogg"))).unwrap();

    let doc = stream(&path, &sessions.0).unwrap();
    assert_eq!((doc.sample_rate(), doc.channel_count()), (8_000, 1));
    assert!(doc.len_frames() > 11_000);

    let mut samples = vec![0.0; 2_000];
    assert_eq!(doc.read(0, 8_200, &mut samples).unwrap(), samples.len());
    let rms = (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt();
    assert!(rms > 0.05, "second stream RMS is {rms}");
}

/// Test 10: cancelled halfway, open returns `Cancelled` and the session folder is gone.
#[test]
fn a_cancelled_open_leaves_nothing_behind() {
    let kit = TempDir::new("cancel");
    let root = TempDir::new("cancel-sessions");
    write_kit(&kit.0, &KitOptions::default()).unwrap();
    for name in [TONES, TONE_FLAC] {
        let cancel = AtomicBool::new(false);
        let mut seen = Vec::new();
        let result = open(
            &kit.0.join(name),
            &opts(&root.0),
            &mut |p| {
                seen.push(p);
                if p >= 0.5 {
                    cancel.store(true, Ordering::Relaxed);
                }
            },
            &cancel,
        );
        assert_eq!(result.unwrap_err(), OpenError::Cancelled, "{name}");
        assert!(seen.iter().any(|p| *p >= 0.5) && seen.iter().all(|p| *p < 1.0), "{name}: stopped part way: {seen:?}");
        assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{name}: progress only goes up");
        assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), 0, "{name}: the session folder is gone");
    }
    // Uncancelled, progress ends at 1.
    let mut last = 0.0;
    stream(&kit.0.join(TONES), &root.0).unwrap();
    open(&kit.0.join(TONES), &opts(&root.0), &mut |p| last = p, &AtomicBool::new(false)).unwrap();
    assert_eq!(last, 1.0);
}

/// A real MP3 (made with ffmpeg's libmp3lame: 1 s, 1 kHz tone at half scale, 44.1 kHz stereo,
/// 128 kbit/s) opens as Mp3 with its rate, channels and length, a peak near half scale, and no
/// warnings.
#[test]
fn a_real_mp3_opens_with_its_rate_channels_and_length() {
    let root = TempDir::new("real-mp3-sessions");
    let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/tone-1k-44k1-stereo.mp3"));
    let doc = stream(&path, &root.0).unwrap();
    let src = doc.source();
    assert_eq!(src.format, FileFormat::Mp3);
    assert_eq!(doc.sample_rate(), 44_100);
    assert_eq!(doc.channel_count(), 2);
    assert!((44_100..=47_000).contains(&doc.len_frames()), "{} frames", doc.len_frames());
    assert!(src.warnings.is_empty(), "{:?}", src.warnings);

    let buf = doc.to_audio_buffer().unwrap();
    let peak = buf.channels.iter().flatten().fold(0.0f32, |p, v| p.max(v.abs()));
    assert!((0.4..=0.6).contains(&peak), "peak is {peak}");
}
