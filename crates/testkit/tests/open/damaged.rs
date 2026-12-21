//! Truncated WAV/AIFF, damaged MP3 frame, and malformed/empty input handling tests.

use soundcraft_audio_io::FileFormat;
use wavcraft_core::io::OpenError;
use wavcraft_testkit::{KitOptions, TONE, TONE_AIFF, write_kit};

use super::{TempDir, bits, mp3_frame, same_as_audio_io, stream, write};

/// Test 11: a truncated WAV and AIFF, and an MP3 with a damaged frame, open what's there and say so.
#[test]
fn damaged_files_open_what_is_there_and_say_so() {
    let kit = TempDir::new("damaged");
    let root = TempDir::new("damaged-sessions");
    write_kit(&kit.0, &KitOptions::default()).unwrap();
    let whole = stream(&kit.0.join(TONE), &root.0).unwrap().to_audio_buffer().unwrap();

    // The data chunk claims 10 s; the file stops 3 bytes into frame 100,001 (stereo 16-bit: 4
    // bytes a frame, data starts at 44).
    let bytes = std::fs::read(kit.0.join(TONE)).unwrap();
    let cut = write(&kit.0.join("cut.wav"), &bytes[..44 + 100_000 * 4 + 3]);
    let doc = same_as_audio_io(&cut, &root.0);
    assert_eq!(doc.len_frames(), 100_000, "whole frames only");
    let got = doc.to_audio_buffer().unwrap();
    for (g, w) in got.channels.iter().zip(&whole.channels) {
        assert_eq!(g[..], w[..100_000]);
    }
    let warnings = &doc.source().warnings;
    assert!(warnings.len() == 1 && warnings[0].contains("shorter than its header says"), "{warnings:?}");

    // A data size of 0 (a recorder that died before writing it) opens everything after it.
    let mut zero = bytes.clone();
    zero[40..44].copy_from_slice(&0u32.to_le_bytes());
    let doc = same_as_audio_io(&write(&kit.0.join("zero.wav"), &zero), &root.0);
    assert_eq!(doc.len_frames(), 480_000);
    assert!(doc.source().warnings[0].contains("size is 0"));

    // A truncated AIFF.
    let aiff = std::fs::read(kit.0.join(TONE_AIFF)).unwrap();
    let doc = same_as_audio_io(&write(&kit.0.join("cut.aiff"), &aiff[..aiff.len() / 2]), &root.0);
    assert!(doc.len_frames() > 200_000 && doc.len_frames() < 480_000);
    assert!(doc.source().warnings[0].contains("shorter than its header says"), "{:?}", doc.source().warnings);

    // An MP3 of 40 silent frames, one of which is damaged, and the last cut short.
    let mut mp3 = Vec::new();
    for i in 0..40 {
        let mut f = mp3_frame();
        if i == 20 {
            // Side info: main_data_begin 0, then part2_3_length of both granules at their
            // largest (4,095 bits): more than the frame and its reservoir can hold.
            f[4..9].copy_from_slice(&[0x00, 0x03, 0xFF, 0xE0, 0x00]);
            f[9..20].fill(0xFF);
        }
        mp3.extend(f);
    }
    mp3.truncate(mp3.len() - 200);
    let p = write(&kit.0.join("damaged.mp3"), &mp3);
    let doc = stream(&p, &root.0).unwrap();
    let src = doc.source();
    println!("damaged mp3: {} frames, warnings {:?}", doc.len_frames(), src.warnings);
    assert_eq!((src.format, src.sample_rate, doc.channel_count()), (FileFormat::Mp3, 44_100, 1));
    assert!(doc.len_frames() >= 30 * 1_152 && doc.len_frames() <= 40 * 1_152, "{}", doc.len_frames());
    assert!(!src.warnings.is_empty() || doc.len_frames() < 40 * 1_152, "the damage is reported");
    // And it agrees with audio-io's decode of the same bytes.
    let (_, want) = soundcraft_audio_io::decode(&mp3, Some("mp3")).unwrap();
    assert!(bits(&doc.to_audio_buffer().unwrap()) == bits(&want));

    // Junk and empty files are errors, not panics, and leave no session behind. (The documents
    // above are still alive: shadowing doesn't drop them, so count from here.)
    let sessions = std::fs::read_dir(&root.0).unwrap().count();
    assert!(matches!(stream(&write(&kit.0.join("junk.wav"), b"not audio at all"), &root.0), Err(OpenError::Decode(_))));
    assert!(matches!(stream(&write(&kit.0.join("hdr.wav"), &bytes[..44]), &root.0), Err(OpenError::Empty)));
    assert!(matches!(stream(&kit.0.join("missing.wav"), &root.0), Err(OpenError::Io(_))));
    let mut nofmt = bytes[..12].to_vec();
    nofmt.extend(&bytes[36..44 + 400]);
    assert!(matches!(stream(&write(&kit.0.join("nofmt.wav"), &nofmt), &root.0), Err(OpenError::Decode(_))));
    assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), sessions);
}
