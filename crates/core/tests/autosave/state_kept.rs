//! Metadata, marker colours and descriptions, and the transcript come back from the journal.

use std::sync::Arc;

use wavcraft_core::autosave::{JOURNAL_FILE, Recovered, Snapshot, recover, seal, unseal, write_journal};
use wavcraft_core::store::Store;
use wavcraft_core::transcript::{Transcript, Word};
use wavcraft_core::{History, Markers};

use super::{TempDir, doc, opts};

/// `n` one-word-per-20-frames words starting at frame 0.
fn words(n: u64) -> Vec<Word> {
    (0..n).map(|i| Word { text: format!("w{i} \"caf\u{e9}\"\n%"), start: i * 20, end: i * 20 + 10 }).collect()
}

/// A history whose steps edit metadata, marker style and the transcript, each on its own.
fn kept_history(s: &Store) -> History {
    let mut h = History::new(doc(s, 20_000, 3_000), u64::MAX);
    let mut meta = h.current().source().meta.clone();
    meta.set("description", "a take, \"one\"\nsecond line").unwrap();
    meta.set("originator", "").unwrap();
    meta.set("time_reference", "48000").unwrap();
    meta.set("INFO.INAM", "A title").unwrap();
    meta.set("xmp_title", "Episode <1> & more").unwrap();
    let state = h.current().with_metadata(meta);
    h.push_metadata("Edit Metadata", state);
    let m = Markers::new().with_added(100..100, Some("a")).and_then(|m| m.with_added(500..900, Some("b"))).unwrap();
    h.push_markers("Add Marker", Arc::new(m.clone()));
    let mut list = m.as_slice().to_vec();
    list[0].color = 3;
    list[1].description = "why this matters\n100% \u{e9}".to_string();
    h.push_markers("Marker Colour", Arc::new(Markers::from_raw(list, m.next_id())));
    h.push_transcript("Transcribe", Arc::new(Transcript::new(48_000, words(50))));
    let mut cut = words(50);
    cut.drain(10..13);
    for w in &mut cut[10..] {
        w.start -= 60;
        w.end -= 60;
    }
    h.push_transcript("Delete Words", Arc::new(Transcript::new(48_000, cut)));
    h.push_transcript("Remove Transcript", None);
    h.go_to(4);
    h
}

#[test]
fn metadata_marker_style_and_transcript_come_back_on_every_step() {
    let t = TempDir::new("kept");
    let s = Store::create_session(Some(&t.0), opts(1 << 20)).unwrap();
    let h = kept_history(&s);
    write_journal(&s, &Snapshot::of(&h)).unwrap();
    let dir = s.dir().to_path_buf();
    let want: Vec<_> = h
        .steps()
        .iter()
        .map(|st| (st.state().source().meta.clone(), st.state().markers().as_ref().clone(), st.state().transcript().cloned()))
        .collect();
    drop(h);
    drop(s);
    let rec = recover(&dir, opts(1 << 20)).unwrap();
    for (i, ((_, st), (meta, markers, transcript))) in rec.steps.iter().zip(&want).enumerate() {
        assert_eq!(&st.source().meta, meta, "metadata of step {i}");
        assert_eq!(st.markers().as_ref(), markers, "markers of step {i}");
        assert_eq!(st.transcript(), transcript.as_ref(), "transcript of step {i}");
    }
    assert_eq!(rec.steps.len(), want.len());
    assert!(rec.extras.iter().all(Vec::is_empty), "the journal's own records are not handed to the app");
    assert!(rec.incomplete.is_empty(), "{:?}", rec.incomplete);
    // What was recovered journals and recovers the same again.
    let store = rec.store.clone();
    let history = rec.into_history(u64::MAX).unwrap();
    write_journal(&store, &Snapshot::of(&history)).unwrap();
}

#[test]
fn an_edit_of_a_long_transcript_adds_little_to_the_journal() {
    let t = TempDir::new("longtranscript");
    let s = Store::create_session(Some(&t.0), opts(1 << 20)).unwrap();
    let mut h = History::new(doc(&s, 20_000, 3_000), u64::MAX);
    h.push_transcript("Transcribe", Arc::new(Transcript::new(48_000, words(20_000))));
    let one = write_journal(&s, &Snapshot::of(&h)).unwrap();
    for i in 1..=20 {
        let mut w = h.current().transcript().unwrap().words.clone();
        w.remove(i * 100);
        for x in &mut w[i * 100..] {
            x.start -= 20;
            x.end -= 20;
        }
        h.push_transcript("Delete Word", Arc::new(Transcript::new(48_000, w)));
    }
    let many = write_journal(&s, &Snapshot::of(&h)).unwrap();
    assert!(one > 100_000, "the transcript is in the journal: {one}");
    assert!(many < one + 20 * 1_000, "each edit writes only what changed: {one} then {many}");
}

#[test]
fn a_bad_state_record_is_skipped_not_fatal() {
    let t = TempDir::new("badstate");
    let s = Store::create_session(Some(&t.0), opts(1 << 20)).unwrap();
    let h = kept_history(&s);
    write_journal(&s, &Snapshot::of(&h)).unwrap();
    let dir = s.dir().to_path_buf();
    drop(h);
    drop(s);
    let j = dir.join(JOURNAL_FILE);
    let text = std::fs::read_to_string(&j).unwrap();
    let mut body = String::new();
    for line in unseal(&text).unwrap().lines() {
        let mut f = line.split(' ');
        match (f.next(), f.next(), f.next()) {
            // A transcript that copies far more words than there are, and unreadable metadata.
            (Some("extra"), Some(i), Some(key @ "doc-transcript")) => body.push_str(&format!("extra {i} {key} 1 48000%204000000000%200%200%0A\n")),
            (Some("extra"), Some(i), Some(key @ "doc-meta")) => body.push_str(&format!("extra {i} {key} 1 nonsense\n")),
            _ => body.push_str(&format!("{line}\n")),
        }
    }
    std::fs::write(&j, seal(&body)).unwrap();
    let rec = recover(&dir, opts(1 << 20)).unwrap();
    assert!(rec.steps.iter().all(|(_, st)| st.transcript().is_none()));
    assert_eq!(rec.steps[rec.cursor].1.markers().len(), 2);
    assert_eq!(rec.incomplete, ["some metadata", "the transcript"]);
}

/// Write `h`'s journal, change its lines with `edit`, and recover it.
fn recover_edited(t: &TempDir, s: Store, h: History, edit: impl FnOnce(Vec<String>) -> Vec<String>) -> Recovered {
    write_journal(&s, &Snapshot::of(&h)).unwrap();
    let dir = s.dir().to_path_buf();
    drop(h);
    drop(s);
    let j = dir.join(JOURNAL_FILE);
    assert!(j.starts_with(&t.0));
    let text = std::fs::read_to_string(&j).unwrap();
    let lines = edit(unseal(&text).unwrap().lines().map(str::to_string).collect());
    std::fs::write(&j, seal(&format!("{}\n", lines.join("\n")))).unwrap();
    recover(&dir, opts(1 << 20)).unwrap()
}

#[test]
fn a_bad_record_never_leaves_an_earlier_value_in_force() {
    let t = TempDir::new("stalestate");
    let s = Store::create_session(Some(&t.0), opts(1 << 20)).unwrap();
    let mut h = History::new(doc(&s, 20_000, 3_000), u64::MAX);
    let marked = Markers::new().with_added(100..100, Some("a")).unwrap();
    for (title, color) in [("first", 1), ("second", 2)] {
        let mut meta = h.current().source().meta.clone();
        meta.set("description", title).unwrap();
        let state = h.current().with_metadata(meta);
        h.push_metadata("Edit Metadata", state);
        let mut list = marked.as_slice().to_vec();
        list[0].color = color;
        h.push_markers("Marker Colour", Arc::new(Markers::from_raw(list, marked.next_id())));
    }
    // The second record of each kind cannot be read.
    let rec = recover_edited(&t, s, h, |mut lines| {
        for key in ["doc-meta", "marker-style"] {
            let line = lines.iter_mut().filter(|l| l.starts_with("extra ") && l.split(' ').nth(2) == Some(key)).nth(1).unwrap();
            let step = line.split(' ').nth(1).unwrap().to_string();
            *line = format!("extra {step} {key} 1 nonsense");
        }
        lines
    });
    assert_eq!(rec.incomplete, ["some metadata", "some marker colours and descriptions"]);
    let last = &rec.steps[rec.cursor].1;
    assert_eq!(last.source().meta, Default::default(), "not the first title");
    assert_eq!(last.markers().as_slice()[0].color, 0, "not the first colour");
    assert_eq!(rec.steps[2].1.markers().as_slice()[0].color, 1, "the steps before are right");
}

#[test]
fn many_changes_to_a_large_transcript_do_not_lose_the_current_one() {
    let t = TempDir::new("manychanges");
    let s = Store::create_session(Some(&t.0), opts(1 << 20)).unwrap();
    let mut h = History::new(doc(&s, 20_000, 3_000), u64::MAX);
    let big = Word { text: "a".repeat(1 << 20), start: 0, end: 10 };
    h.push_transcript("Transcribe", Arc::new(Transcript::new(48_000, vec![big.clone()])));
    // 1100 more records that each copy the 1 MiB word: over 1 GiB of copying in all.
    let rec = recover_edited(&t, s, h, |mut lines| {
        let at = lines.iter().position(|l| l.starts_with("cursor ")).unwrap();
        for _ in 0..1100 {
            lines.insert(at, "extra 1 doc-transcript 1 48000%201%200%200%0A".to_string());
        }
        lines
    });
    assert_eq!(rec.steps[rec.cursor].1.transcript().unwrap().words, [big]);
    assert!(rec.incomplete.is_empty(), "{:?}", rec.incomplete);
}
