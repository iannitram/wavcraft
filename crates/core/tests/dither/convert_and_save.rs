//! Integration tests for dither through Convert Sample Type and WAV saving.

use super::*;

// ---- through Convert Sample Type and a save -------------------------------------------------

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-dither-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Build a mono 48 kHz document from `data`.
fn doc_of(dir: &std::path::Path, data: &[f32]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let ch = Channel::from_pieces(data.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()));
    DocState::new(s.clone(), vec![ch], 48_000, SourceFormat::synthetic(48_000, 1)).unwrap()
}

/// Read raw 16-bit PCM samples after the 44-byte WAV header.
fn read_i16(path: &std::path::Path) -> Vec<i16> {
    let b = std::fs::read(path).unwrap();
    b[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect()
}

/// Run `convert` using parsed settings text.
fn converted(doc: &DocState, text: &str) -> DocState {
    let s = ConvertSettings::parse(text).unwrap();
    convert::convert(doc, &s, &AtomicBool::new(false), &mut |_| {}).unwrap().state
}

#[test]
fn convert_settings_carry_dither_to_the_save_and_it_spans_blocks() {
    let t = TempDir::new("save");
    let n = BLOCK_FRAMES * 3 + 123; // several blocks, so the state must carry across them
    let (x, _) = tone(1 << 16, 1e-5);
    let x: Vec<f32> = x.iter().cycle().take(n).copied().collect();
    let doc = doc_of(&t.0.join("s"), &x);

    // Off: exact rounding.
    let plain = converted(&doc, "bits=16");
    assert!(plain.source().dither.is_off());
    let (p_off, p_on) = (t.0.join("off.wav"), t.0.join("on.wav"));
    save_wav(&plain, &p_off, SampleType::Int16, &mut |_| {}).unwrap();
    assert!(read_i16(&p_off).iter().all(|&v| v == 0));

    // On: the saved file equals quantising the whole channel in one go with the same settings.
    let on = converted(&doc, "bits=16 dither=tpdf shaping=light");
    assert_eq!(on.source().dither, settings(DitherType::Triangular, Shaping::Light));
    save_wav(&on, &p_on, SampleType::for_source(on.source()), &mut |_| {}).unwrap();
    let want = run(&settings(DitherType::Triangular, Shaping::Light), &x, 16);
    let got: Vec<i32> = read_i16(&p_on).iter().map(|&v| i32::from(v)).collect();
    assert_eq!(got, want);

    // 32-bit float is not a reduction: no dither touches it.
    let p_f = t.0.join("f.wav");
    save_wav(&on, &p_f, SampleType::Float32, &mut |_| {}).unwrap();
    let b = std::fs::read(&p_f).unwrap();
    let first = f32::from_le_bytes(b[b.len() - 4 * n..][..4].try_into().unwrap());
    assert_eq!(first, x[0]);
}

#[test]
fn dither_settings_text_round_trips_and_rejects_nonsense() {
    let s = ConvertSettings::parse("bits=16 dither=tpdf shaping=strong").unwrap();
    assert_eq!(s.dither, Some(settings(DitherType::Triangular, Shaping::Strong)));
    assert_eq!(ConvertSettings::parse(&s.to_text()).unwrap(), s);
    assert_eq!(ConvertSettings::parse("dither=rectangular").unwrap().dither, Some(settings(DitherType::Rectangular, Shaping::None)));
    assert_eq!(ConvertSettings::parse("bits=24").unwrap().dither, None);
    for bad in ["dither=gaussian", "shaping=extreme", "seed=x"] {
        assert!(ConvertSettings::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn a4_save_as_16_bit_uses_the_dither_choice() {
    let t = TempDir::new("a44");
    // -90 dBFS, 1 kHz at 48 kHz, in a document with a float source.
    let x: Vec<f32> = (0..48_000).map(|i| (10f64.powf(-4.5) * (2.0 * PI * 1000.0 * i as f64 / 48_000.0).sin()) as f32).collect();
    let doc = doc_of(&t.0.join("s"), &x);
    let (p_off, p_on) = (t.0.join("off.wav"), t.0.join("on.wav"));

    save_dithered(&doc, &p_off, SaveFormat::Wav, SampleType::Int16, AiffKind::Aiff, DitherSettings::default(), &mut |_| {}).unwrap();
    let off = read_i16(&p_off);
    assert_eq!(off.len(), x.len());
    for (i, &v) in off.iter().enumerate() {
        assert_eq!(i32::from(v), quantize(x[i], 16), "sample {i}");
        assert!((-1..=1).contains(&v));
    }

    let tri = settings(DitherType::Triangular, Shaping::None);
    save_dithered(&doc, &p_on, SaveFormat::Wav, SampleType::Int16, AiffKind::Aiff, tri, &mut |_| {}).unwrap();
    let on = read_i16(&p_on);
    assert_eq!(on.len(), off.len());
    assert!(on.iter().zip(&off).filter(|(a, b)| a != b).count() >= 1000);
    assert!(on.iter().any(|&v| v.unsigned_abs() >= 2));
}

#[test]
fn a4_save_as_at_the_files_own_depth_ignores_the_dither_choice() {
    let t = TempDir::new("a44-own");
    let (x, _) = tone(1 << 16, 1e-5);
    let doc = doc_of(&t.0.join("s"), &x);
    let sixteen = converted(&doc, "bits=16");
    let (a, b) = (t.0.join("a.wav"), t.0.join("b.wav"));
    let tri = settings(DitherType::Triangular, Shaping::None);
    save_dithered(&sixteen, &a, SaveFormat::Wav, SampleType::Int16, AiffKind::Aiff, tri, &mut |_| {}).unwrap();
    save_wav(&sixteen, &b, SampleType::Int16, &mut |_| {}).unwrap();
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
}
