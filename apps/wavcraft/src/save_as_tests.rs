//! What Save As leaves behind for the next plain Save: the file (also after a crash), its sample
//! type, and its tags.

#[path = "save_as_tests/support.rs"]
mod support;

use super::*;
use support::*;

#[test]
fn a_recovered_document_saves_to_the_file_it_was_last_saved_to() {
    let scratch = Scratch::new("recover");
    let (song, copy) = (scratch.0.join("song.wav"), scratch.0.join("song-edit.wav"));
    write_wav(&song);
    let original = std::fs::read(&song).unwrap();
    let (mut app, ctx) = a_window(scratch.0.join("sessions"));
    open_file(&mut app, &ctx, &song);
    edit(&mut app);
    autosave(&mut app, &ctx);
    save(&mut app, &ctx, Some(&copy), Some(SampleType::Float32));
    edit(&mut app);
    autosave(&mut app, &ctx);

    let (mut app, ctx) = crash_and_recover(app, &scratch);
    assert_eq!(app.doc_path, copy);
    save(&mut app, &ctx, None, None);
    assert_eq!(std::fs::read(&song).unwrap(), original, "the file first opened is not touched");
    assert_eq!(wavcraft_core::probe::probe(&copy).unwrap().frames, 3_800, "both edits are in the copy");
    assert_eq!(sample_format(&copy), soundcraft_audio_io::SampleFormat::Float32, "with its own sample type");
}

#[test]
fn a_save_as_alone_updates_the_journal() {
    let scratch = Scratch::new("journal");
    let (song, copy) = (scratch.0.join("song.wav"), scratch.0.join("song-edit.wav"));
    write_wav(&song);
    let (mut app, ctx) = a_window(scratch.0.join("sessions"));
    open_file(&mut app, &ctx, &song);
    edit(&mut app);
    autosave(&mut app, &ctx);
    save(&mut app, &ctx, Some(&copy), None);
    autosave(&mut app, &ctx);
    let (app, _) = crash_and_recover(app, &scratch);
    assert_eq!(app.doc_path, copy);
}

#[test]
fn a_journal_that_does_not_name_the_file_makes_the_first_save_ask() {
    let scratch = Scratch::new("old-journal");
    let song = scratch.0.join("song.wav");
    write_wav(&song);
    let original = std::fs::read(&song).unwrap();
    let (mut app, ctx) = a_window(scratch.0.join("sessions"));
    open_file(&mut app, &ctx, &song);
    edit(&mut app);
    let history = &app.editor.as_ref().unwrap().history;
    wavcraft_core::autosave::write_journal(history.current().store(), &wavcraft_core::autosave::Snapshot::of(history)).unwrap();

    let (mut app, ctx) = crash_and_recover(app, &scratch);
    // The file dialog opens, and is cancelled.
    app.scripted_pick = Some(None);
    save(&mut app, &ctx, None, None);
    assert!(app.scripted_pick.is_none(), "the save asked where to go");
    assert_eq!(std::fs::read(&song).unwrap(), original);
}

#[test]
fn a_plain_save_keeps_the_type_chosen_in_save_as() {
    let scratch = Scratch::new("type");
    let (song, copy) = (scratch.0.join("song.wav"), scratch.0.join("float.wav"));
    write_wav(&song);
    let (mut app, ctx) = a_window(scratch.0.join("sessions"));
    open_file(&mut app, &ctx, &song);
    save(&mut app, &ctx, Some(&copy), Some(SampleType::Float32));
    edit(&mut app);
    save(&mut app, &ctx, None, None);
    assert_eq!(sample_format(&copy), soundcraft_audio_io::SampleFormat::Float32);

    // The type goes with the document: another one keeps its own.
    open_file(&mut app, &ctx, &song);
    edit(&mut app);
    save(&mut app, &ctx, None, None);
    assert_eq!(sample_format(&song), soundcraft_audio_io::SampleFormat::Int16);
    app.switch_doc(0).unwrap();
    assert_eq!(app.doc_path, copy);
    edit(&mut app);
    save(&mut app, &ctx, None, None);
    assert_eq!(sample_format(&copy), soundcraft_audio_io::SampleFormat::Float32, "also after a switch and back");
}

#[test]
fn a_plain_save_uses_the_save_as_dither_again() {
    let scratch = Scratch::new("dither");
    let (song, float, down) = (scratch.0.join("song.wav"), scratch.0.join("float.wav"), scratch.0.join("down.wav"));
    write_wav(&song);
    let (mut app, ctx) = a_window(scratch.0.join("sessions"));
    open_file(&mut app, &ctx, &song);
    save(&mut app, &ctx, Some(&float), Some(SampleType::Float32));
    open_file(&mut app, &ctx, &float);
    let dither = DitherSettings { dither: DitherType::Triangular, ..DitherSettings::default() };
    app.save_dither = Some(dither);
    save(&mut app, &ctx, Some(&down), Some(SampleType::Int16));
    app.save_dither = None;
    let dithered = std::fs::read(&down).unwrap();
    save(&mut app, &ctx, None, None);
    assert_eq!(sample_format(&down), soundcraft_audio_io::SampleFormat::Int16);
    assert!(std::fs::read(&down).unwrap() == dithered, "the same samples, the same dither, the same file");
}

#[test]
fn include_metadata_off_leaves_an_aiffs_markers_out() {
    let scratch = Scratch::new("aiff-meta");
    let (song, with, without) = (scratch.0.join("song.wav"), scratch.0.join("with.aiff"), scratch.0.join("without.aiff"));
    write_wav(&song);
    let (mut app, ctx) = a_window(scratch.0.join("sessions"));
    open_file(&mut app, &ctx, &song);
    let marks = wavcraft_core::markers::Markers::from_items(vec![("Verse".to_string(), 100, 100)]);
    let state = app.editor.as_ref().unwrap().history.current().with_markers(Arc::new(marks));
    app.editor.as_mut().unwrap().history.push("Add Marker", state);
    let has_mark = |p: &Path| std::fs::read(p).unwrap().windows(4).any(|w| w == b"MARK");
    save(&mut app, &ctx, Some(&with), None);
    app.include_meta = false;
    save(&mut app, &ctx, Some(&without), None);
    assert!(has_mark(&with) && !has_mark(&without));
}
