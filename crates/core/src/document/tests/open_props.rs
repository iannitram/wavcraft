//! Opening, peak cache hits/misses, properties, and error handling tests for `Document`.

use super::{BitDepth, Document, EncodeOptions, FileFormat, OpenError, OpenOptions, Path, SampleFormat, ramp};
use crate::AudioBuffer;
use std::sync::atomic::AtomicBool;

#[test]
fn a_wav_opens_with_its_format_and_one_overview_per_channel() {
    let buf = ramp(48_000, 2);
    let bytes =
        soundcraft_audio_io::encode(&buf, &EncodeOptions { format: FileFormat::Wav, bit_depth: BitDepth::Float32, ..EncodeOptions::default() })
            .unwrap();
    let doc = Document::from_bytes(Path::new("take 1.wav"), &bytes).unwrap();
    assert_eq!((doc.frames(), doc.sample_rate(), doc.channels()), (48_000, 48_000, 2));
    assert_eq!(doc.info.sample_format, SampleFormat::Float32);
    assert_eq!(doc.peaks.len(), 2);
    assert_eq!(doc.name(), "take 1.wav");
    assert!((doc.duration_secs() - 1.0).abs() < 1e-9);
    assert_eq!(doc.audio_buffer().unwrap(), buf, "a float WAV round trip is exact");
}

#[test]
fn a_second_open_loads_the_peaks_from_the_cache_and_a_changed_file_does_not() {
    let dir = std::env::temp_dir().join(format!("wavcraft-doc-peaks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let wav = |frames: usize| {
        soundcraft_audio_io::encode(
            &ramp(frames, 2),
            &EncodeOptions { format: FileFormat::Wav, bit_depth: BitDepth::Int16, ..EncodeOptions::default() },
        )
        .unwrap()
    };
    let file = dir.join("take.wav");
    std::fs::write(&file, wav(96_000)).unwrap();
    let opts = OpenOptions { sessions_root: Some(dir.join("sessions")), peak_cache: Some(dir.join("peaks")), ..OpenOptions::default() };
    let open = |opts: &OpenOptions| Document::open_in(&file, opts, &mut |_| {}, &AtomicBool::new(false)).unwrap();
    let first = open(&opts);
    assert_eq!(first.peak_report.result, "miss");
    let second = open(&opts);
    assert_eq!(second.peak_report.result, "hit");
    assert_eq!(second.peaks, first.peaks, "the cached overview is the computed one");
    assert_eq!(second.waveform_columns(0, 0.0, 96_000.0, 200), first.waveform_columns(0, 0.0, 96_000.0, 200));
    // The audio itself still comes through the store.
    assert_eq!(second.audio_buffer().unwrap(), first.audio_buffer().unwrap());
    // A different file at the same path: stale, computed again, then a hit again.
    std::fs::write(&file, wav(120_000)).unwrap();
    assert_eq!(open(&opts).peak_report.result, "stale");
    assert_eq!(open(&opts).peak_report.result, "hit");
    // With no cache folder, nothing is read or written.
    let off = OpenOptions { peak_cache: None, ..opts.clone() };
    assert_eq!(open(&off).peak_report.result, "off");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn properties_list_the_file_and_what_it_carries() {
    let dir = std::env::temp_dir().join(format!("wavcraft-doc-props-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bwf = soundcraft_audio_io::BwfInfo { description: "scene 4".into(), originator: "kit".into(), time_reference: 480, ..Default::default() };
    let bytes = soundcraft_audio_io::encode(
        &ramp(96_000, 2),
        &EncodeOptions { format: FileFormat::Wav, bit_depth: BitDepth::Int24, bwf: Some(bwf), ..EncodeOptions::default() },
    )
    .unwrap();
    let file = dir.join("props.wav");
    std::fs::write(&file, &bytes).unwrap();
    let doc =
        Document::open_in(&file, &OpenOptions { sessions_root: Some(dir.join("s")), ..OpenOptions::default() }, &mut |_| {}, &AtomicBool::new(false))
            .unwrap();
    let rows = doc.properties();
    let get = |k: &str| rows.iter().find(|r| r.0 == k).map(|r| r.1.clone()).unwrap_or_default();
    assert_eq!(get("Path"), file.display().to_string());
    assert_eq!(get("Format"), "WAV");
    assert_eq!(get("Sample rate"), "48000 Hz");
    assert_eq!(get("Channels"), "2");
    assert_eq!(get("Bit depth"), "24-bit integer");
    assert!(get("Duration").starts_with("0:02.000") && get("Duration").contains("96000 frames"), "{}", get("Duration"));
    assert!(get("Size").ends_with(&format!("({} bytes)", bytes.len())), "{}", get("Size"));
    // Broadcast Wave fields show only when the reader found them.
    if doc.info.bwf.is_some() {
        assert_eq!(get("BWF description"), "scene 4");
    }
    // In-memory audio has no path or size.
    let mem = Document::from_buffer(ramp(480, 1)).unwrap().properties();
    assert_eq!(mem[0], ("Path", "(not saved)".to_string()));
    assert_eq!(mem[6].1, "(no file)");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn junk_and_empty_audio_are_errors_not_panics() {
    assert!(matches!(Document::from_bytes(Path::new("x.wav"), b"not audio at all"), Err(OpenError::Decode(_))));
    assert_eq!(Document::from_buffer(AudioBuffer::new(48_000, 2, 0)).unwrap_err(), OpenError::Empty);
    assert_eq!(Document::from_buffer(AudioBuffer::new(0, 1, 100)).unwrap_err(), OpenError::Empty);
    assert!(matches!(Document::open(Path::new("definitely/not/here.wav")), Err(OpenError::Io(_))));
}
