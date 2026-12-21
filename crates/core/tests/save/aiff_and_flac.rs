//! AIFF, FLAC, 32-bit integer round-trips, failure cleanup, and extension-based format selection.

use std::path::Path;

use wavcraft_core::save::{SampleType, SaveFormat, save, save_failing_after, temp_files};
use wavcraft_core::store::BLOCK_FRAMES;

use super::{RATE, TempDir, bits, content, doc_from, exact, float_data, reopen};

/// `data` as 16-bit samples read back (what a 16-bit save holds).
fn data_quantized(data: &[Vec<f32>]) -> Vec<Vec<f32>> {
    data.iter().map(|c| c.iter().map(|&x| wavcraft_core::save::quantize(x, 16) as f32 / 32768.0).collect()).collect()
}

#[test]
fn f35_aiff_round_trips_each_sample_type() {
    let t = TempDir::new("aiff");
    let frames = 2 * BLOCK_FRAMES + 123;
    for (ty, data) in [(SampleType::Int16, exact(16, frames)), (SampleType::Int24, exact(24, frames)), (SampleType::Float32, float_data(frames))] {
        let doc = doc_from(&t.0.join(format!("{ty:?}-store")), &data);
        let path = t.0.join(format!("{ty:?}.aiff"));
        save(&doc, &path, SaveFormat::Aiff, ty, &mut |_| {}).unwrap();
        let back = reopen(&path, &t.0.join("sessions"));
        assert_eq!((back.sample_rate(), back.channel_count(), back.len_frames()), (RATE, 2, frames as u64), "{ty:?}");
        assert_eq!(back.source().format, soundcraft_audio_io::FileFormat::Aiff);
        assert_eq!(bits(&content(&back)), bits(&data), "{ty:?} bit for bit");
        assert_eq!(SampleType::for_source(back.source()), ty, "{ty:?}: the type is kept");
    }
}

#[test]
fn f35_thirty_two_bit_integer_round_trips_within_the_step_in_wav_and_aiff() {
    let t = TempDir::new("int32");
    let data = float_data(BLOCK_FRAMES + 5).into_iter().map(|c| c.into_iter().map(|x| x.clamp(-1.0, 0.999)).collect()).collect::<Vec<Vec<f32>>>();
    let doc = doc_from(&t.0.join("store"), &data);
    for (format, name) in [(SaveFormat::Wav, "a.wav"), (SaveFormat::Aiff, "a.aif")] {
        let path = t.0.join(name);
        save(&doc, &path, format, SampleType::Int32, &mut |_| {}).unwrap();
        let back = content(&reopen(&path, &t.0.join("s")));
        for (a, b) in data.iter().flatten().zip(back.iter().flatten()) {
            assert!((a - b).abs() <= 1e-6, "{format:?}: {a} vs {b}");
        }
    }
}

#[test]
fn f35_flac_round_trips_16_and_24_bit_bit_for_bit() {
    let t = TempDir::new("flac");
    for frames in [1usize, 10, 4096, 4097, 2 * BLOCK_FRAMES + 123] {
        for (ty, bits_n) in [(SampleType::Int16, 16), (SampleType::Int24, 24)] {
            let data = exact(bits_n, frames);
            let doc = doc_from(&t.0.join(format!("{frames}-{bits_n}-store")), &data);
            let path = t.0.join(format!("{frames}-{bits_n}.flac"));
            save(&doc, &path, SaveFormat::Flac, ty, &mut |_| {}).unwrap();
            let back = reopen(&path, &t.0.join("sessions"));
            assert_eq!((back.sample_rate(), back.channel_count(), back.len_frames()), (RATE, 2, frames as u64), "{frames} frames, {ty:?}");
            assert_eq!(back.source().format, soundcraft_audio_io::FileFormat::Flac);
            assert_eq!(bits(&content(&back)), bits(&data), "{frames} frames, {ty:?} bit for bit");
        }
    }
}

#[test]
fn f35_flac_compresses_quiet_and_silent_audio() {
    let t = TempDir::new("flacsize");
    let frames = 4 * BLOCK_FRAMES;
    let silent = vec![vec![0.0f32; frames]; 2];
    let tone: Vec<Vec<f32>> = (0..2).map(|_| (0..frames).map(|k| (k as f32 * 0.05).sin() * 0.5).collect()).collect();
    for (name, data, max_ratio) in [("silent", silent, 50), ("tone", tone, 1)] {
        let doc = doc_from(&t.0.join(format!("{name}-store")), &data);
        let path = t.0.join(format!("{name}.flac"));
        save(&doc, &path, SaveFormat::Flac, SampleType::Int16, &mut |_| {}).unwrap();
        let raw = frames * 2 * 2;
        let size = std::fs::metadata(&path).unwrap().len() as usize;
        assert!(size * max_ratio < raw, "{name}: {size} bytes of {raw}, wanted under 1/{max_ratio}");
        assert_eq!(bits(&content(&reopen(&path, &t.0.join("s")))), bits(&data_quantized(&data)), "{name}");
    }
}

#[test]
fn f35_flac_refuses_32_bit_and_leaves_the_target_whole() {
    let t = TempDir::new("flacrefuse");
    let doc = doc_from(&t.0.join("store"), &exact(16, 1000));
    let target = t.0.join("keep.flac");
    std::fs::write(&target, b"the original bytes").unwrap();
    for ty in [SampleType::Int32, SampleType::Float32] {
        assert!(save(&doc, &target, SaveFormat::Flac, ty, &mut |_| {}).is_err(), "{ty:?}");
    }
    assert_eq!(std::fs::read(&target).unwrap(), b"the original bytes");
    assert!(temp_files(&target).is_empty());
    assert_eq!(SaveFormat::Flac.fit(SampleType::Float32), SampleType::Int24);
}

#[test]
fn f35_a_failed_aiff_or_flac_save_leaves_no_temp_file_and_the_original_whole() {
    let t = TempDir::new("failfmt");
    let doc = doc_from(&t.0.join("store"), &exact(16, 3 * BLOCK_FRAMES));
    for (format, name, ty) in [
        (SaveFormat::Aiff, "x.aiff", SampleType::Int24),
        (SaveFormat::Flac, "x.flac", SampleType::Int16),
        (SaveFormat::Aiff, "y.aiff", SampleType::Float32),
    ] {
        let target = t.0.join(name);
        std::fs::write(&target, b"the original bytes").unwrap();
        assert!(save_failing_after(&doc, &target, format, ty, BLOCK_FRAMES as u64).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"the original bytes", "{name}: target untouched");
        assert!(temp_files(&target).is_empty(), "{name}: no temp file left behind");
        save(&doc, &target, format, ty, &mut |_| {}).unwrap();
        assert_ne!(std::fs::read(&target).unwrap(), b"the original bytes");
        assert!(temp_files(&target).is_empty());
    }
}

#[test]
fn f35_the_extension_picks_the_format() {
    for (name, want) in [
        ("a.wav", Some(SaveFormat::Wav)),
        ("a.WAV", Some(SaveFormat::Wav)),
        ("a.aif", Some(SaveFormat::Aiff)),
        ("a.AIFF", Some(SaveFormat::Aiff)),
        ("a.flac", Some(SaveFormat::Flac)),
        ("a.mp3", Some(SaveFormat::Mp3)),
        ("a", None),
    ] {
        assert_eq!(SaveFormat::from_path(Path::new(name)), want, "{name}");
    }
}
