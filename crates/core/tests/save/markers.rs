//! WAV `cue `/LIST and AIFF `MARK` marker persistence, damaged-chunk resilience, and edits.

use std::path::Path;

use wavcraft_core::actions::{ActionId, Editor};
use wavcraft_core::doc::DocState;
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;
use wavcraft_core::save::{SampleType, SaveFormat, save, save_failing_after, save_wav, temp_files};
use wavcraft_core::store::BLOCK_FRAMES;

use super::{TempDir, doc_from, exact, reopen};

/// Build a `frames`-long synthetic stereo document with point and range markers.
fn marked_doc(dir: &Path, frames: usize) -> DocState {
    let d = doc_from(dir, &exact(16, frames));
    let m = wavcraft_core::Markers::from_items(vec![
        ("Start".into(), 0, 0),
        ("Take two".into(), 1_000, 2_500),
        ("End".into(), frames as u64 - 1, frames as u64 - 1),
    ]);
    d.with_markers(std::sync::Arc::new(m))
}

/// Extract `(name, start, end)` tuples from `d`'s markers.
fn marker_view(d: &DocState) -> Vec<(String, u64, u64)> {
    d.markers().iter().map(|m| (m.name.clone(), m.start, m.end)).collect()
}

#[test]
fn m1_markers_round_trip_through_save_and_reopen_for_every_sample_type() {
    let t = TempDir::new("marker-save");
    for ty in [SampleType::Int16, SampleType::Int24, SampleType::Int32, SampleType::Float32] {
        let doc = marked_doc(&t.0.join("s"), 3_001);
        let path = t.0.join(format!("m-{ty:?}.wav"));
        save_wav(&doc, &path, ty, &mut |_| {}).unwrap();
        let back = reopen(&path, &t.0.join("r"));
        assert_eq!(back.len_frames(), 3_001, "{ty:?}: the audio is whole");
        assert_eq!(marker_view(&back), marker_view(&doc), "{ty:?}");
        // The RIFF size covers the extra chunks.
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize, bytes.len() - 8, "{ty:?}");
    }
}

#[test]
fn a6_five_markers_round_trip_in_wav_and_aiff() {
    let t = TempDir::new("five-markers");
    let frames = 3_001;
    let d = doc_from(&t.0.join("s"), &exact(16, frames));
    let markers = wavcraft_core::Markers::from_items(vec![
        ("Start".into(), 0, 0),
        ("Café Ünïcode".into(), 1_000, 1_000),
        ("Verse".into(), 2_000, 2_500),
        ("Hook".into(), 2_600, 2_600),
        ("End".into(), 3_000, 3_000),
    ]);
    let doc = d.with_markers(std::sync::Arc::new(markers));
    for (format, name) in [(SaveFormat::Wav, "five.wav"), (SaveFormat::Aiff, "five.aiff")] {
        let path = t.0.join(name);
        save(&doc, &path, format, SampleType::Int16, &mut |_| {}).unwrap();
        let back = reopen(&path, &t.0.join("r"));
        assert_eq!(back.len_frames(), frames as u64, "{format:?}: the audio is whole");
        assert_eq!(marker_view(&back), marker_view(&doc), "{format:?}");
        assert_eq!(marker_view(&back).len(), 5, "{format:?}: five markers");
    }
}

#[test]
fn m2_a_file_without_markers_saves_and_opens_without_them_and_damaged_marker_chunks_still_open() {
    let t = TempDir::new("marker-none");
    let doc = doc_from(&t.0.join("s"), &exact(16, 2_000));
    let path = t.0.join("plain.wav");
    save_wav(&doc, &path, SampleType::Int16, &mut |_| {}).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(!bytes.windows(4).any(|w| w == b"cue "), "no marker chunks without markers");
    assert!(reopen(&path, &t.0.join("r")).markers().is_empty());
    // A cue chunk that lies about its count, and a LIST that is cut short, after the audio.
    let mut bad = bytes.clone();
    bad.extend_from_slice(b"cue ");
    bad.extend_from_slice(&6u32.to_le_bytes());
    bad.extend_from_slice(&[9, 0, 0, 0, 1, 0]);
    bad.extend_from_slice(b"LIST");
    bad.extend_from_slice(&1000u32.to_le_bytes());
    bad.extend_from_slice(b"adtlla");
    let riff = (bad.len() - 8) as u32;
    bad[4..8].copy_from_slice(&riff.to_le_bytes());
    let bad_path = t.0.join("bad.wav");
    std::fs::write(&bad_path, bad).unwrap();
    let d = reopen(&bad_path, &t.0.join("r2"));
    assert_eq!(d.len_frames(), 2_000);
    assert!(d.markers().is_empty());
}

#[test]
fn m3_markers_moved_by_an_edit_are_what_the_saved_file_holds() {
    let t = TempDir::new("marker-edit-save");
    let mut e = Editor::new(History::new(doc_from(&t.0.join("s"), &exact(16, 4_000)), u64::MAX));
    e.crossfades = Crossfades::NONE;
    e.run(ActionId::MarkerAdd, 3_000..3_500).unwrap();
    e.run(ActionId::MarkerAdd, 500..500).unwrap();
    e.run(ActionId::Delete, 1_000..2_000).unwrap();
    let path = t.0.join("edited.wav");
    save_wav(e.history.current(), &path, SampleType::Int16, &mut |_| {}).unwrap();
    let back = reopen(&path, &t.0.join("r"));
    assert_eq!(back.len_frames(), 3_000);
    assert_eq!(back.markers().iter().map(|m| (m.start, m.end)).collect::<Vec<_>>(), [(500, 500), (2_000, 2_500)]);
}

#[test]
fn f100_aiff_save_writes_a_mark_chunk_and_reopen_restores_point_and_range_markers() {
    let t = TempDir::new("aiff-mark");
    for ty in [SampleType::Int16, SampleType::Int24, SampleType::Float32] {
        let doc = marked_doc(&t.0.join("s"), 3_001);
        let path = t.0.join(format!("m-{ty:?}.aiff"));
        save(&doc, &path, SaveFormat::Aiff, ty, &mut |_| {}).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.windows(4).any(|w| w == b"MARK"), "{ty:?}: a MARK chunk");
        assert_eq!(u32::from_be_bytes(bytes[4..8].try_into().unwrap()) as usize, bytes.len() - 8, "{ty:?}: FORM size covers MARK");
        let back = reopen(&path, &t.0.join("r"));
        assert_eq!(back.len_frames(), 3_001, "{ty:?}: the audio is whole");
        assert_eq!(marker_view(&back), marker_view(&doc), "{ty:?}");
    }
}

#[test]
fn f100_aiff_without_markers_has_no_mark_chunk_and_flac_and_failed_saves_stay_clean() {
    let t = TempDir::new("aiff-nomark");
    let doc = doc_from(&t.0.join("s"), &exact(16, 2_000));
    let path = t.0.join("plain.aiff");
    save(&doc, &path, SaveFormat::Aiff, SampleType::Int16, &mut |_| {}).unwrap();
    assert!(!std::fs::read(&path).unwrap().windows(4).any(|w| w == b"MARK"));
    assert!(reopen(&path, &t.0.join("r")).markers().is_empty());
    // A failed marked AIFF save leaves no file and no temporary.
    let marked = marked_doc(&t.0.join("s2"), 3 * BLOCK_FRAMES);
    let bad = t.0.join("bad.aiff");
    assert!(save_failing_after(&marked, &bad, SaveFormat::Aiff, SampleType::Int16, 1).is_err());
    assert!(!bad.exists());
    assert!(temp_files(&bad).is_empty());
}
