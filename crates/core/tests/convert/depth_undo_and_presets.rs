//! Bit depth labels, undo/redo, interpret rate, cancel, WAV save, text round-trip, and presets.

use super::*;

#[test]
fn bit_depth_is_a_label_that_changes_what_a_save_writes_and_no_sample() {
    let t = TempDir::new("bits");
    let data = sine(48_000, 100.0, 4800, 0.5);
    let doc = doc_at(&t.0, 48_000, std::slice::from_ref(&data));
    assert_eq!(SampleType::for_source(doc.source()), SampleType::Float32);
    let out = run(&doc, &ConvertSettings::parse("bits=16").unwrap());
    assert_eq!(SampleType::for_source(out.source()), SampleType::Int16);
    assert!(Arc::ptr_eq(out.channel(0).unwrap(), doc.channel(0).unwrap()), "no sample copied");
    let out24 = run(&doc, &ConvertSettings::parse("bits=24").unwrap());
    assert_eq!(SampleType::for_source(out24.source()), SampleType::Int24);
    // Choosing what the document already has changes nothing.
    let e = convert::convert(&doc, &ConvertSettings::parse("bits=32").unwrap(), &AtomicBool::new(false), &mut |_| {}).unwrap();
    assert!(e.is_noop());
}

#[test]
fn a_conversion_is_one_undoable_step() {
    let t = TempDir::new("undo");
    let doc = doc_at(&t.0, 44_100, &[sine(44_100, 500.0, 44_100, 0.5), sine(44_100, 700.0, 44_100, 0.5)]);
    let before = content(&doc);
    let mut ed = Editor::new(History::new(doc, u64::MAX));
    let s = ConvertSettings::parse("rate=22050 channels=1 bits=16").unwrap();
    let e = convert::convert(ed.history.current(), &s, &AtomicBool::new(false), &mut |_| {}).unwrap();
    ed.history.push_edit(e);
    let now = ed.history.current().clone();
    assert_eq!((now.sample_rate(), now.channel_count(), now.len_frames()), (22_050, 1, 22_050));
    assert_eq!(ed.history.steps().len(), 2, "Open plus one step");
    assert_eq!(ed.history.undo_label(), Some("Convert Sample Type"));
    ed.history.undo();
    let back = ed.history.current();
    assert_eq!((back.sample_rate(), back.channel_count(), back.len_frames()), (44_100, 2, 44_100));
    assert_eq!(content(back), before);
    ed.history.redo();
    assert_eq!(ed.history.current().sample_rate(), 22_050);
}

#[test]
fn interpret_sample_rate_relabels_without_touching_a_sample() {
    let t = TempDir::new("interp");
    let doc = doc_at(&t.0, 44_100, &[sine(44_100, 500.0, 44_100, 0.5)]);
    let mut ed = Editor::new(History::new(doc.clone(), u64::MAX));
    let e = convert::interpret_rate(&doc, 48_000).unwrap();
    assert_eq!(e.label, "Interpret Sample Rate");
    ed.history.push_edit(e);
    let now = ed.history.current().clone();
    assert_eq!((now.sample_rate(), now.len_frames()), (48_000, 44_100), "same frames, new rate");
    assert_eq!(content(&now), content(&doc));
    assert_eq!(ed.history.steps().len(), 2, "recorded even though every channel is shared");
    ed.history.undo();
    assert_eq!(ed.history.current().sample_rate(), 44_100);
    assert!(convert::interpret_rate(&doc, 44_100).unwrap().is_noop());
    assert!(convert::interpret_rate(&doc, 0).is_err());
}

#[test]
fn cancel_stops_a_conversion_and_changes_nothing() {
    let t = TempDir::new("cancel");
    let doc = doc_at(&t.0, 44_100, &[vec![0.1; BLOCK_FRAMES * 2]]);
    let r = convert::convert(&doc, &rate(48_000), &AtomicBool::new(true), &mut |_| {});
    assert!(matches!(r, Err(wavcraft_core::EditError::Cancelled)));
}

/// Read `(format_tag, channels, sample_rate, bits_per_sample)` from a WAV header.
fn wav_header(path: &Path) -> (u16, u16, u32, u16) {
    let b = std::fs::read(path).unwrap();
    let u16at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    (u16at(20), u16at(22), u32::from_le_bytes([b[24], b[25], b[26], b[27]]), u16at(34))
}

#[test]
fn a_converted_document_saves_at_its_new_rate_channels_and_depth() {
    let t = TempDir::new("save");
    let doc = doc_at(&t.0.join("s"), 48_000, &[sine(48_000, 300.0, 48_000, 0.5), sine(48_000, 400.0, 48_000, 0.5)]);
    let out = run(&doc, &ConvertSettings::parse("rate=24000 channels=1 bits=16").unwrap());
    let file = t.0.join("out.wav");
    save_wav(&out, &file, SampleType::for_source(out.source()), &mut |_| {}).unwrap();
    // (format tag, channels, rate, bits)
    assert_eq!(wav_header(&file), (1, 1, 24_000, 16));
    assert_eq!(std::fs::metadata(&file).unwrap().len(), 44 + 24_000 * 2);
}

#[test]
fn settings_text_round_trips_and_rejects_nonsense() {
    let s = ConvertSettings::parse("rate=44100 channels=1 bits=24 quality=best mix=30,70").unwrap();
    assert_eq!(
        s,
        ConvertSettings {
            rate: Some(44_100),
            channels: Some(1),
            mix_pct: vec![30.0, 70.0],
            bits: Some(SampleType::Int24),
            dither: None,
            quality: Quality::Best
        }
    );
    assert_eq!(ConvertSettings::parse(&s.to_text()).unwrap(), s);
    for bad in ["rate=fast", "bits=12", "quality=ultra", "colour=red", "rate"] {
        assert!(ConvertSettings::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn presets_save_reload_and_delete_and_the_built_in_ones_stay() {
    let t = TempDir::new("presets");
    let path = t.0.join("convert-presets.txt");
    let mut f = PresetFile::load(Some(path.clone()));
    assert!(f.user().is_empty());
    let builtin = builtin_presets();
    assert!(builtin.len() >= 3);
    assert!(f.all().len() == builtin.len());
    let s = ConvertSettings::parse("rate=32000 channels=1 bits=16 quality=normal").unwrap();
    f.save("Phone memo", s.clone()).unwrap();
    f.save("phone MEMO", s.clone()).unwrap();
    assert_eq!(f.user().len(), 1, "same name replaces");
    let again = PresetFile::load(Some(path.clone()));
    assert_eq!(again.find("Phone memo").unwrap().settings, s);
    assert!(f.save(&builtin[0].name, s.clone()).is_err(), "built-in name refused");
    assert!(f.save("a|b", s.clone()).is_err());
    assert!(f.delete(&builtin[0].name).is_err());
    f.delete("Phone memo").unwrap();
    assert!(PresetFile::load(Some(path)).user().is_empty());
    assert!(f.delete("Phone memo").is_err());
}
