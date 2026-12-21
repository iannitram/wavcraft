//! High-rate resampling and mono mixdown tests for MP3 export.

use super::{TempDir, doc_at, reopen, tone};
use wavcraft_core::mp3_options::Mp3Options;
use wavcraft_core::save::save_mp3;

#[test]
fn a_96k_stereo_tone_exports_to_48k_mp3() {
    let dir = TempDir::new("rate-96k");
    // 5 seconds at 96 kHz: 480,000 frames of 1 kHz stereo tone at 0.5 peak (-9.03 dBFS RMS).
    let doc = doc_at(&dir.0, 96_000, &tone(96_000, 1000.0, 0.5, 480_000, 2));
    let target = dir.0.join("out96.mp3");
    save_mp3(&doc, &target, Mp3Options::default(), &mut |_| {}).unwrap();

    let bytes = std::fs::read(&target).unwrap();
    assert_eq!(&bytes[36..40], b"Info", "no Info tag at the start of the file");
    let tag_frames = u32::from_be_bytes(bytes[44..48].try_into().unwrap());
    assert!(tag_frames > 0, "Info tag still holds placeholder");

    let sessions = dir.0.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let back = reopen(&target, &sessions);
    assert_eq!(back.channel_count(), 2);
    assert_eq!(back.sample_rate(), 48_000);
    let frames = back.len_frames();
    assert!((240_000..=243_500).contains(&frames), "{frames} frames");

    for ch in 0..2 {
        let mut middle = vec![0f32; 48_000];
        assert_eq!(back.read(ch, 96_000, &mut middle).unwrap(), middle.len());
        let mean_square = middle.iter().map(|x| f64::from(*x) * f64::from(*x)).sum::<f64>() / middle.len() as f64;
        let rms_db = 10.0 * mean_square.log10();
        assert!((rms_db - (-9.03)).abs() <= 0.5, "ch {ch} middle-second RMS is {rms_db} dBFS");
    }
}

#[test]
fn an_88_2k_stereo_tone_exports_to_44_1k_mp3() {
    let dir = TempDir::new("rate-88k2");
    // 5 seconds at 88.2 kHz: 441,000 frames -> resampled to 44.1 kHz MP3.
    let doc = doc_at(&dir.0, 88_200, &tone(88_200, 1000.0, 0.5, 441_000, 2));
    let target = dir.0.join("out88.mp3");
    save_mp3(&doc, &target, Mp3Options::default(), &mut |_| {}).unwrap();

    let sessions = dir.0.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let back = reopen(&target, &sessions);
    assert_eq!(back.channel_count(), 2);
    assert_eq!(back.sample_rate(), 44_100);
    let frames = back.len_frames();
    assert!((220_500..=224_000).contains(&frames), "{frames} frames");

    let mut middle = vec![0f32; 44_100];
    assert_eq!(back.read(0, 88_200, &mut middle).unwrap(), middle.len());
    let mean_square = middle.iter().map(|x| f64::from(*x) * f64::from(*x)).sum::<f64>() / middle.len() as f64;
    let rms_db = 10.0 * mean_square.log10();
    assert!((rms_db - (-9.03)).abs() <= 0.5, "middle-second RMS is {rms_db} dBFS");
}

#[test]
fn a_96k_stereo_tone_mixes_down_to_mono_48k_mp3() {
    let dir = TempDir::new("rate-96k-mono");
    let left = tone(96_000, 1000.0, 0.5, 480_000, 1).remove(0);
    let right = vec![0.0_f32; 480_000];
    let doc = doc_at(&dir.0, 96_000, &[left, right]);
    let target = dir.0.join("out96-mono.mp3");
    save_mp3(&doc, &target, Mp3Options { bitrate_kbps: 128, mono: true }, &mut |_| {}).unwrap();

    let sessions = dir.0.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let back = reopen(&target, &sessions);
    assert_eq!(back.channel_count(), 1);
    assert_eq!(back.sample_rate(), 48_000);
    let mut middle = vec![0f32; 48_000];
    assert_eq!(back.read(0, 96_000, &mut middle).unwrap(), middle.len());
    let mean_square = middle.iter().map(|x| f64::from(*x) * f64::from(*x)).sum::<f64>() / middle.len() as f64;
    let rms_db = 10.0 * mean_square.log10();
    assert!((rms_db - (-15.05)).abs() <= 0.5, "middle-second RMS is {rms_db} dBFS");
}

#[test]
fn mono_from_stereo_is_the_average() {
    let dir = TempDir::new("mono");
    // Left: a 1 kHz sine at 0.5 peak (-6 dBFS). Right: silent. The mix is half the left.
    let left = tone(48_000, 1000.0, 0.5, 240_000, 1).remove(0);
    let right = vec![0.0_f32; 240_000];
    let doc = doc_at(&dir.0, 48_000, &[left, right]);
    let target = dir.0.join("out.mp3");
    save_mp3(&doc, &target, Mp3Options { bitrate_kbps: 128, mono: true }, &mut |_| {}).unwrap();
    let len = std::fs::metadata(&target).unwrap().len();
    assert!((78_400..=81_600).contains(&len), "file is {len} bytes");

    let sessions = dir.0.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let back = reopen(&target, &sessions);
    assert_eq!(back.channel_count(), 1);
    assert_eq!(back.sample_rate(), 48_000);
    // The middle second: the left sine at half amplitude, an RMS of -15.05 dBFS. A copy of only
    // the left channel would read -9.03 dBFS.
    let mut middle = vec![0f32; 48_000];
    assert_eq!(back.read(0, 120_000, &mut middle).unwrap(), middle.len());
    let mean_square = middle.iter().map(|x| f64::from(*x) * f64::from(*x)).sum::<f64>() / middle.len() as f64;
    let rms_db = 10.0 * mean_square.log10();
    assert!((rms_db - (-15.05)).abs() <= 0.5, "middle-second RMS is {rms_db} dBFS");
}

#[test]
fn mono_on_a_mono_document_is_unchanged() {
    let dir = TempDir::new("mono-mono");
    let doc = doc_at(&dir.0, 48_000, &[tone(48_000, 1000.0, 0.5, 240_000, 1).remove(0)]);
    let target = dir.0.join("out.mp3");
    save_mp3(&doc, &target, Mp3Options { bitrate_kbps: 128, mono: true }, &mut |_| {}).unwrap();
    let sessions = dir.0.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let back = reopen(&target, &sessions);
    assert_eq!(back.channel_count(), 1);
    let mut middle = vec![0f32; 48_000];
    assert_eq!(back.read(0, 120_000, &mut middle).unwrap(), middle.len());
    let mean_square = middle.iter().map(|x| f64::from(*x) * f64::from(*x)).sum::<f64>() / middle.len() as f64;
    let rms_db = 10.0 * mean_square.log10();
    assert!((rms_db - (-9.03)).abs() <= 0.5, "middle-second RMS is {rms_db} dBFS");
}
