//! Metadata editing, undo, and `bext` time-reference tests.

use std::path::Path;

use wavcraft_core::actions::{ActionId, Editor};
use wavcraft_core::doc::history::History;
use wavcraft_core::save::{SampleType, save_wav};

use super::helpers::{IXML, TempDir, body, fmt16, ids, open_doc, pcm, rich_file, riff};

#[test]
fn editing_metadata_is_one_undoable_step_and_reaches_the_file() {
    let t = TempDir::new("edit");
    let f = t.0.join("a.wav");
    std::fs::write(&f, rich_file(5_000)).unwrap();
    let doc = open_doc(&f, &t.0.join("s"));
    let mut hist = History::new(doc, u64::MAX);
    let mut meta = hist.current().source().meta.clone();
    meta.set("description", "new description").unwrap();
    meta.set("title", "New title").unwrap();
    meta.set("artist", "Someone").unwrap();
    let next = hist.current().with_metadata(meta);
    hist.push_metadata("Edit Metadata", next);
    assert_eq!(hist.steps().len(), 2);
    assert_eq!(hist.undo_label(), Some("Edit Metadata"));
    let out = t.0.join("out.wav");
    save_wav(hist.current(), &out, SampleType::Int16, &mut |_| {}).unwrap();
    let b = std::fs::read(&out).unwrap();
    assert_eq!(&body(&b, b"bext")[..13], b"new descripti");
    let list = body(&b, b"LIST");
    let text = String::from_utf8_lossy(list).into_owned();
    assert!(text.contains("New title") && text.contains("Someone") && text.contains("ISFT"), "{text:?}");
    assert_eq!(body(&b, b"iXML"), IXML);
    // Undo: the metadata is the original again.
    hist.undo();
    assert_eq!(hist.current().source().meta.get("description").unwrap(), "scene one");
    assert_eq!(hist.current().source().meta.get("title").unwrap(), "Old title");
}

#[test]
fn deleting_from_the_start_moves_the_time_reference_and_other_edits_do_not() {
    let t = TempDir::new("timeref");
    let f = t.0.join("a.wav");
    std::fs::write(&f, rich_file(100_000)).unwrap();
    let doc = open_doc(&f, &t.0.join("s"));
    let mut ed = Editor::new(History::new(doc, u64::MAX));
    // An edit in the middle leaves it alone.
    ed.run(ActionId::Delete, 50_000..60_000).unwrap();
    let mid = t.0.join("mid.wav");
    save_wav(ed.history.current(), &mid, SampleType::Int16, &mut |_| {}).unwrap();
    let tr = |p: &Path| u64::from_le_bytes(body(&std::fs::read(p).unwrap(), b"bext")[338..346].try_into().unwrap());
    assert_eq!(tr(&mid), 5_000_000);
    // Deleting the first 1000 frames moves the start by 1000 samples.
    ed.run(ActionId::Delete, 0..1000).unwrap();
    let cut = t.0.join("cut.wav");
    save_wav(ed.history.current(), &cut, SampleType::Int16, &mut |_| {}).unwrap();
    assert_eq!(tr(&cut), 5_001_000);
}

#[test]
fn setting_a_bext_field_on_a_plain_file_gives_it_a_bext() {
    let t = TempDir::new("create");
    let f = t.0.join("plain.wav");
    std::fs::write(&f, riff(&[fmt16(), pcm(2000)])).unwrap();
    let doc = open_doc(&f, &t.0.join("s"));
    let mut meta = doc.source().meta.clone();
    meta.set("originator", "WavCraft test").unwrap();
    let doc = doc.with_metadata(meta);
    let out = t.0.join("o.wav");
    save_wav(&doc, &out, SampleType::Int16, &mut |_| {}).unwrap();
    let b = std::fs::read(&out).unwrap();
    assert_eq!(ids(&b), ["fmt ", "bext", "data"]);
    assert_eq!(&body(&b, b"bext")[256..269], b"WavCraft test");
}
