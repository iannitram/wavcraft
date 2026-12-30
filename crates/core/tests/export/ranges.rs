//! Tests for exporting range markers, filename sanitisation, selective export, and failed writes.

use super::*;

#[test]
fn exported_ranges_are_sample_identical_to_the_source_ranges_and_overlap_is_allowed() {
    let t = TempDir::new("ranges");
    let src = data(2);
    let ranges = [("Verse", 1000u64, 70_000u64), ("Chorus", 60_000, 130_000), ("Tail", 130_000, 140_000)];
    let doc = doc_from(&t.0.join("s"), &src, &ranges);
    let out = t.0.join("out");
    let files = export_ranges(&doc, &out, None, "song", &opts(DEFAULT_RANGE_PATTERN), &mut |_| {}).unwrap();
    assert_eq!(names(&out), ["Chorus.wav", "Tail.wav", "Verse.wav"]);
    assert_eq!(files.len(), 3);
    for ((_, a, b), f) in ranges.iter().zip(&files) {
        let d = reopen(f, &t.0.join("r"));
        assert_eq!(d.channel_count(), 2);
        assert_eq!(d.len_frames(), b - a);
        for (ch, source) in src.iter().enumerate() {
            assert_eq!(bits(&channel_of(&d, ch)), bits(&source[*a as usize..*b as usize]), "{f:?} channel {ch}");
        }
    }
    assert!(temp_files(&out.join("Verse.wav")).is_empty());
}

#[test]
fn names_are_sanitised_numbered_and_never_replace_a_file() {
    let t = TempDir::new("names");
    let doc = doc_from(&t.0.join("s"), &data(1), &[("../evil/name", 0, 100), ("a:b", 200, 300), ("a:b", 400, 500), ("CON", 600, 700)]);
    let out = t.0.join("out");
    export_ranges(&doc, &out, None, "song", &opts("{index}_{name}"), &mut |_| {}).unwrap();
    assert_eq!(names(&out), ["001__evil_name.wav", "002_a_b.wav", "003_a_b.wav", "004__CON.wav"]);
    // Same names again: both sets are kept, and a pattern without an index still gives distinct names.
    std::fs::write(out.join("keep.wav"), b"owner's file").unwrap();
    export_ranges(&doc, &out, None, "song", &opts("keep"), &mut |_| {}).unwrap();
    assert_eq!(std::fs::read(out.join("keep.wav")).unwrap(), b"owner's file");
    assert!(out.join("keep_2.wav").exists() && out.join("keep_3.wav").exists() && out.join("keep_4.wav").exists() && out.join("keep_5.wav").exists());
    // Nothing escaped the folder.
    assert_eq!(names(&t.0).iter().filter(|n| n.ends_with(".wav")).count(), 0);
}

#[test]
fn only_the_chosen_ranges_are_exported_and_points_are_skipped() {
    let t = TempDir::new("only");
    let mut doc = doc_from(&t.0.join("s"), &data(1), &[("A", 0, 100), ("B", 200, 300)]);
    let m = doc.markers().with_added(500..500, Some("P")).unwrap();
    doc = doc.with_markers(Arc::new(m));
    let ids: Vec<u64> = doc.markers().iter().filter(|m| m.name == "B").map(|m| m.id).collect();
    let out = t.0.join("out");
    export_ranges(&doc, &out, Some(&ids), "s", &opts("{name}"), &mut |_| {}).unwrap();
    assert_eq!(names(&out), ["B.wav"]);
    export_ranges(&doc, &t.0.join("all"), None, "s", &opts("{name}"), &mut |_| {}).unwrap();
    assert_eq!(names(&t.0.join("all")), ["A.wav", "B.wav"], "the point marker has no audio");
    let none = doc_from(&t.0.join("s2"), &data(1), &[]);
    assert!(matches!(export_ranges(&none, &t.0.join("o3"), None, "s", &opts("{name}"), &mut |_| {}), Err(ExportError::Nothing(_))));
}

#[test]
fn a_failed_write_leaves_no_temporary_file_and_nothing_at_the_name() {
    let t = TempDir::new("fail");
    let doc = doc_from(&t.0.join("s"), &data(2), &[("Long", 0, 100_000)]);
    let out = t.0.join("out");
    let mut o = opts("{name}");
    o.fail_after = Some(BLOCK_FRAMES as u64);
    let err = export_ranges(&doc, &out, None, "s", &o, &mut |_| {}).unwrap_err();
    assert!(matches!(err, ExportError::Save { .. }), "{err}");
    assert_eq!(names(&out), Vec::<String>::new(), "no target and no temp file");
    let err = extract_channels(
        &doc,
        &out,
        "s",
        &{
            let mut o = opts("{name}_{channel}");
            o.fail_after = Some(BLOCK_FRAMES as u64);
            o
        },
        &mut |_| {},
    )
    .unwrap_err();
    assert!(matches!(err, ExportError::Save { .. }));
    assert_eq!(names(&out), Vec::<String>::new());
}
