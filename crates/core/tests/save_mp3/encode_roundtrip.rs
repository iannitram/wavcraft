//! Core MP3 save format, round-trip, atomic failure, channel validation, and streaming tests.

use std::path::Path;

use super::{BLOCK_FRAMES, TempDir, doc_at, reopen, tone};
use wavcraft_core::mp3_options::Mp3Options;
use wavcraft_core::save::{SampleType, SaveError, SaveFormat, save, save_failing_after, save_mp3, temp_files};

#[test]
fn mp3_is_a_save_format() {
    assert_eq!(SaveFormat::from_path(Path::new("a.MP3")), Some(SaveFormat::Mp3));
    assert_eq!(SaveFormat::parse(" mp3 "), Some(SaveFormat::Mp3));
    assert_eq!(SaveFormat::Mp3.name(), "MP3");
    assert_eq!(SaveFormat::Mp3.extension(), "mp3");
    assert!(SaveFormat::Mp3.accepts(SampleType::Float32));
}

#[test]
fn a_stereo_tone_round_trips_at_192() {
    let dir = TempDir::new("tone");
    let doc = doc_at(&dir.0, 44_100, &tone(44_100, 1000.0, 0.5, 441_000, 2));
    let target = dir.0.join("tone.mp3");
    save_mp3(&doc, &target, Mp3Options::default(), &mut |_| {}).unwrap();
    let len = std::fs::metadata(&target).unwrap().len();
    assert!((238_000..=243_000).contains(&len), "file is {len} bytes");

    // The finished Info tag replaced the placeholder at the start: a stereo first frame has 32
    // bytes of side information after its 4-byte header, so "Info" sits at 36 and the frame count
    // (big-endian, after the id and flags) at 44. The placeholder has none, so this fails without the copy.
    let bytes = std::fs::read(&target).unwrap();
    assert_eq!(&bytes[36..40], b"Info", "no Info tag at the start of the file");
    let tag_frames = u32::from_be_bytes(bytes[44..48].try_into().unwrap());
    assert!(tag_frames > 0, "the Info tag still holds the placeholder (0 frames)");
    let tagged = u64::from(tag_frames) * 1152;
    assert!((441_000..=444_500).contains(&tagged), "the tag counts {tagged} samples");

    let target2 = dir.0.join("tone2.mp3");
    save(&doc, &target2, SaveFormat::Mp3, SampleType::Float32, &mut |_| {}).unwrap();
    let len2 = std::fs::metadata(&target2).unwrap().len();
    assert!((238_000..=243_000).contains(&len2), "save() file is {len2} bytes");

    let sessions = dir.0.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let back = reopen(&target, &sessions);
    assert_eq!(back.channel_count(), 2);
    assert_eq!(back.sample_rate(), 44_100);
    let frames = back.len_frames();
    assert!((441_000..=444_500).contains(&frames), "{frames} frames");

    // The middle second of channel 0: a 1 kHz sine at 0.5 peak has an RMS of -9.03 dBFS.
    let mut middle = vec![0f32; 44_100];
    assert_eq!(back.read(0, 220_500, &mut middle).unwrap(), middle.len());
    let mean_square = middle.iter().map(|x| f64::from(*x) * f64::from(*x)).sum::<f64>() / middle.len() as f64;
    let rms_db = 10.0 * mean_square.log10();
    assert!((rms_db - (-9.03)).abs() <= 0.5, "middle-second RMS is {rms_db} dBFS");
}

#[test]
fn a_failed_mp3_save_leaves_the_target_whole() {
    let dir = TempDir::new("fail");
    let doc = doc_at(&dir.0, 44_100, &tone(44_100, 1000.0, 0.5, 441_000, 2));
    let target = dir.0.join("out.mp3");
    std::fs::write(&target, b"old mp3 bytes").unwrap();
    let err = save_failing_after(&doc, &target, SaveFormat::Mp3, SampleType::Float32, BLOCK_FRAMES as u64).unwrap_err();
    assert!(matches!(err, SaveError::Io(_)), "{err:?}");
    assert_eq!(std::fs::read(&target).unwrap(), b"old mp3 bytes");
    assert!(temp_files(&target).is_empty());
}

#[test]
fn a_6_channel_file_is_refused() {
    let dir = TempDir::new("channels");
    let doc = doc_at(&dir.0, 48_000, &vec![vec![0.0_f32; 48_000]; 6]);
    let target = dir.0.join("out.mp3");
    let err = save_mp3(&doc, &target, Mp3Options::default(), &mut |_| {}).unwrap_err();
    match err {
        SaveError::Unsupported(m) => assert!(m.contains("mono or stereo"), "{m}"),
        other => panic!("expected Unsupported, got {other:?}"),
    }
    assert!(!target.exists());
    assert!(temp_files(&target).is_empty());
}

#[test]
fn save_mp3_streams_frames_to_temp_file_during_encode() {
    let dir = TempDir::new("stream-disk");
    // 10 seconds at 48 kHz (480,000 frames > 7 blocks of BLOCK_FRAMES) at 320 kbps (~400 KB).
    let doc = doc_at(&dir.0, 48_000, &tone(48_000, 1000.0, 0.5, 480_000, 2));
    let target = dir.0.join("streamed.mp3");
    let mut mid_sizes = Vec::new();
    save_mp3(&doc, &target, Mp3Options { bitrate_kbps: 320, mono: false }, &mut |p| {
        if p > 0.1 && p < 0.99 {
            let temps = temp_files(&target);
            assert_eq!(temps.len(), 1, "expected one atomic temp file during encode");
            let len = std::fs::metadata(&temps[0]).unwrap().len();
            mid_sizes.push(len);
        }
    })
    .unwrap();

    assert!(mid_sizes.len() >= 3, "expected multiple mid-encode progress callbacks, got {}", mid_sizes.len());
    assert!(mid_sizes.first().copied().unwrap_or(0) > 0, "expected bytes written to temp file mid-encode");
    assert!(
        mid_sizes.last().copied().unwrap_or(0) > mid_sizes.first().copied().unwrap_or(0),
        "expected temp file to grow across blocks: {mid_sizes:?}"
    );

    let bytes = std::fs::read(&target).unwrap();
    assert_eq!(&bytes[36..40], b"Info", "Info tag not patched at offset 0");
    let tag_frames = u32::from_be_bytes(bytes[44..48].try_into().unwrap());
    assert!(tag_frames > 0, "Info tag frame count was not patched");
}
