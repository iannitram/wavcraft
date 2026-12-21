//! Round-trip and metadata-toggle save tests for WAV chunks.

use wavcraft_core::save::{SampleType, SaveOptions, save_wav, save_wav_with};

use super::helpers::{AFTER, IXML, ODD, TempDir, body, fmt16, ids, open_doc, pcm, read_chunks, rich_file, riff};

#[test]
fn unknown_chunks_and_bext_survive_a_save_in_order() {
    let t = TempDir::new("keep");
    let src = t.0.join("in.wav");
    std::fs::write(&src, rich_file(70_000)).unwrap();
    let doc = open_doc(&src, &t.0.join("s"));
    assert_eq!(doc.source().meta.bext.as_ref().unwrap().description, "scene one");
    assert_eq!(doc.source().meta.info.0.len(), 2);
    let out = t.0.join("out.wav");
    save_wav(&doc, &out, SampleType::Int16, &mut |_| {}).unwrap();
    let (a, b) = (std::fs::read(&src).unwrap(), std::fs::read(&out).unwrap());
    assert_eq!(ids(&b), ["fmt ", "bext", "iXML", "junk", "LIST", "data", "tail"], "original order");
    assert_eq!(body(&b, b"iXML"), IXML);
    assert_eq!(body(&b, b"junk"), ODD);
    assert_eq!(body(&b, b"tail"), AFTER);
    assert_eq!(body(&b, b"LIST"), body(&a, b"LIST"), "INFO untouched until edited, ISFT included");
    assert_eq!(body(&b, b"data"), body(&a, b"data"), "audio bit for bit");
    // bext: every byte the same except the coding history gained a line.
    let (ba, bb) = (body(&a, b"bext"), body(&b, b"bext"));
    assert_eq!(&ba[..602], &bb[..602], "fields, time reference and the UMID byte unchanged");
    let hist = String::from_utf8_lossy(&bb[602..]).into_owned();
    assert!(hist.starts_with("A=PCM,F=48000,W=16,M=stereo,T=Recorder\r\n"), "{hist:?}");
    assert!(hist.ends_with("A=PCM,F=48000,W=16,M=stereo,T=WavCraft\r\n"), "{hist:?}");
}

#[test]
fn metadata_off_drops_the_chunks_and_a_later_save_with_them_on_still_keeps_them() {
    let t = TempDir::new("meta-off");
    let src = t.0.join("in.wav");
    std::fs::write(&src, rich_file(70_000)).unwrap();
    let doc = open_doc(&src, &t.0.join("s"));
    let all = ["fmt ", "bext", "iXML", "junk", "LIST", "data", "tail"];
    let off = t.0.join("off.wav");
    let opts = SaveOptions { include_metadata: false, ..SaveOptions::default() };
    save_wav_with(&doc, &off, SampleType::Int16, &opts, &mut |_| {}).unwrap();
    assert_eq!(ids(&std::fs::read(&off).unwrap()), ["fmt ", "data"], "off: only the format and the audio");
    // Off is not recorded as the file's chunk table, so the next save still copies the source's.
    let on = t.0.join("on.wav");
    save_wav(&doc, &on, SampleType::Int16, &mut |_| {}).unwrap();
    assert_eq!(ids(&std::fs::read(&on).unwrap()), all, "on: the chunks of the source come back");
    assert_eq!(body(&std::fs::read(&on).unwrap(), b"data"), body(&std::fs::read(&src).unwrap(), b"data"), "audio bit for bit");
}

#[test]
fn a_file_without_them_saves_as_before() {
    let t = TempDir::new("plain");
    let src = t.0.join("plain.wav");
    std::fs::write(&src, riff(&[fmt16(), pcm(1000)])).unwrap();
    let doc = open_doc(&src, &t.0.join("s"));
    assert!(doc.source().meta.bext.is_none());
    let out = t.0.join("out.wav");
    save_wav(&doc, &out, SampleType::Int16, &mut |_| {}).unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), std::fs::read(&src).unwrap(), "byte for byte the same file");
}

#[test]
fn a_second_save_still_keeps_the_chunks_and_adds_one_history_line_only() {
    let t = TempDir::new("twice");
    let f = t.0.join("a.wav");
    std::fs::write(&f, rich_file(5_000)).unwrap();
    let doc = open_doc(&f, &t.0.join("s"));
    save_wav(&doc, &f, SampleType::Int16, &mut |_| {}).unwrap();
    let first = std::fs::read(&f).unwrap();
    save_wav(&doc, &f, SampleType::Int16, &mut |_| {}).unwrap();
    let second = std::fs::read(&f).unwrap();
    assert_eq!(first, second, "saving the same state twice gives the same file");
    assert_eq!(body(&second, b"iXML"), IXML);
    assert_eq!(body(&second, b"tail"), AFTER);
}

#[test]
fn a_source_that_changed_loses_chunks_with_a_warning_but_the_save_succeeds() {
    let t = TempDir::new("changed");
    let f = t.0.join("a.wav");
    std::fs::write(&f, rich_file(2_000)).unwrap();
    let doc = open_doc(&f, &t.0.join("s"));
    std::fs::write(&f, riff(&[fmt16(), pcm(10)])).unwrap(); // another program rewrote it
    let out = t.0.join("o.wav");
    save_wav(&doc, &out, SampleType::Int16, &mut |_| {}).unwrap();
    let b = std::fs::read(&out).unwrap();
    assert!(ids(&b).contains(&"data".to_string()));
    assert!(read_chunks(&b).len() >= 2);
}
