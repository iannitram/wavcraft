//! A FLAC or AIFF saved in its own format keeps its tags, unless metadata is switched off.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

use wavcraft_core::DocState;
use wavcraft_core::save::{AiffKind, SampleType, SaveFormat, SaveOptions, save, save_format_with};

use super::{TempDir, bits, content, doc_from, exact, reopen};

/// A Vorbis comment body with one comment.
fn comments(text: &str) -> Vec<u8> {
    [&2u32.to_le_bytes()[..], b"me", &1u32.to_le_bytes(), &(text.len() as u32).to_le_bytes(), text.as_bytes()].concat()
}

/// A PICTURE body: a front cover with `data` as its image.
fn picture(data: &[u8]) -> Vec<u8> {
    let mut out = [&3u32.to_be_bytes()[..], &9u32.to_be_bytes(), b"image/png", &0u32.to_be_bytes()].concat();
    out.extend_from_slice(&[0; 16]);
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(data);
    out
}

/// The metadata blocks of a FLAC file, in order: type and body. Checks that only the last is marked last.
fn blocks(path: &Path) -> Vec<(u8, Vec<u8>)> {
    let file = std::fs::read(path).unwrap();
    let (mut at, mut out) = (4, Vec::new());
    loop {
        let size = u32::from_be_bytes([0, file[at + 1], file[at + 2], file[at + 3]]) as usize;
        out.push((file[at] & 0x7f, file[at + 4..at + 4 + size].to_vec()));
        let last = file[at] & 0x80 != 0;
        at += 4 + size;
        if last {
            assert_eq!(file[at], 0xff, "audio follows the last block");
            return out;
        }
    }
}

/// Write a FLAC of `data` to `path` with `extra` blocks in place of the encoder's comment block.
fn tagged_flac(t: &TempDir, path: &Path, data: &[Vec<f32>], extra: &[(u8, Vec<u8>)]) {
    let doc = doc_from(&t.0.join("made"), data);
    save(&doc, path, SaveFormat::Flac, SampleType::Int16, &mut |_| {}).unwrap();
    let own: usize = blocks(path).iter().map(|(_, b)| 4 + b.len()).sum();
    let file = std::fs::read(path).unwrap();
    let mut out = file[..42].to_vec();
    for (i, (kind, body)) in extra.iter().enumerate() {
        out.push(kind | if i + 1 == extra.len() { 0x80 } else { 0 });
        out.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
        out.extend_from_slice(body);
    }
    out.extend_from_slice(&file[4 + own..]);
    std::fs::write(path, out).unwrap();
}

/// Save `doc` in `format` with metadata on or off.
fn save_meta(doc: &DocState, path: &Path, format: SaveFormat, include_metadata: bool) {
    let opts = SaveOptions { include_metadata, ..SaveOptions::default() };
    save_format_with(doc, path, format, SampleType::Int16, AiffKind::Aiff, &opts, &mut |_| {}).unwrap();
}

#[test]
fn a_flac_saved_in_place_keeps_its_comments_and_pictures() {
    let t = TempDir::new("flac-tags");
    let (path, data) = (t.0.join("a.flac"), exact(16, 10_000));
    let (title, cover) = ((4, comments("TITLE=Kept")), (6, picture(&[7; 300_001])));
    // Padding and a seek table (which would describe the old audio) are left behind.
    tagged_flac(&t, &path, &data, &[(3, vec![0; 18]), title.clone(), (1, vec![0; 64]), cover.clone()]);
    let doc = reopen(&path, &t.0.join("sessions"));
    for save_no in 1..=2 {
        save_meta(&doc, &path, SaveFormat::Flac, true);
        assert_eq!(blocks(&path)[1..], [title.clone(), cover.clone()], "save {save_no}");
        assert_eq!(bits(&content(&reopen(&path, &t.0.join("sessions")))), bits(&data));
    }
    let copy = t.0.join("copy.flac");
    save_meta(&doc, &copy, SaveFormat::Flac, true);
    assert_eq!(blocks(&copy)[1..], [title, cover], "Save As too");
    save_meta(&doc, &copy, SaveFormat::Flac, false);
    assert_eq!(blocks(&copy).len(), 2, "metadata off: only the encoder's empty comment block");
}

#[test]
fn a_flac_with_only_a_picture_gets_the_encoders_comment_block() {
    let t = TempDir::new("flac-picture");
    let (path, cover) = (t.0.join("a.flac"), (6, picture(b"png")));
    tagged_flac(&t, &path, &exact(16, 5_000), std::slice::from_ref(&cover));
    let doc = reopen(&path, &t.0.join("sessions"));
    save_meta(&doc, &path, SaveFormat::Flac, true);
    let kinds: Vec<u8> = blocks(&path).iter().map(|(k, _)| *k).collect();
    assert_eq!(kinds, [0, 4, 6]);
    reopen(&path, &t.0.join("sessions"));
}

#[test]
fn a_flac_keeps_its_tags_after_a_save_as_wav_between() {
    let t = TempDir::new("flac-wav-flac");
    let (path, title) = (t.0.join("a.flac"), (4, comments("TITLE=Kept")));
    tagged_flac(&t, &path, &exact(16, 5_000), std::slice::from_ref(&title));
    let doc = reopen(&path, &t.0.join("sessions"));
    save(&doc, &t.0.join("b.wav"), SaveFormat::Wav, SampleType::Int16, &mut |_| {}).unwrap();
    save_meta(&doc, &path, SaveFormat::Flac, true);
    assert_eq!(blocks(&path)[1..], [title]);
}

/// The chunks of an AIFF file: id and body.
fn chunks(path: &Path) -> Vec<([u8; 4], Vec<u8>)> {
    let file = std::fs::read(path).unwrap();
    assert_eq!(u32::from_be_bytes(file[4..8].try_into().unwrap()) as usize, file.len() - 8, "the FORM size");
    let (mut at, mut out) = (12, Vec::new());
    while at < file.len() {
        let size = u32::from_be_bytes(file[at + 4..at + 8].try_into().unwrap()) as usize;
        out.push((file[at..at + 4].try_into().unwrap(), file[at + 8..at + 8 + size].to_vec()));
        at += 8 + size + (size & 1);
    }
    out
}

#[test]
fn an_aiff_saved_in_place_keeps_its_text_chunks() {
    let t = TempDir::new("aiff-tags");
    let (path, data) = (t.0.join("a.aiff"), exact(16, 5_001));
    save(&doc_from(&t.0.join("made"), &data), &path, SaveFormat::Aiff, SampleType::Int16, &mut |_| {}).unwrap();
    let mut file = std::fs::read(&path).unwrap();
    let kept: [(&[u8; 4], &[u8]); 5] = [(b"NAME", b"Odd"), (b"AUTH", b"Me"), (b"(c) ", b"2026"), (b"ID3 ", b"ID3\x04"), (b"APPL", b"XMP <x/>")];
    for (id, body) in kept.into_iter().chain([(b"APPL", &b"PDX4old"[..]), (b"INST", &[0; 20][..])]) {
        file.extend_from_slice(id);
        file.extend_from_slice(&(body.len() as u32).to_be_bytes());
        file.extend_from_slice(body);
        file.resize(file.len().next_multiple_of(2), 0);
    }
    let size = (file.len() as u32 - 8).to_be_bytes();
    file[4..8].copy_from_slice(&size);
    std::fs::write(&path, file).unwrap();
    let doc = reopen(&path, &t.0.join("sessions"));
    for save_no in 1..=2 {
        save_meta(&doc, &path, SaveFormat::Aiff, true);
        let want: Vec<([u8; 4], Vec<u8>)> = kept.iter().map(|(id, b)| (**id, b.to_vec())).collect();
        assert_eq!(chunks(&path)[2..], want, "save {save_no}");
        assert_eq!(bits(&content(&reopen(&path, &t.0.join("sessions")))), bits(&data));
    }
    save_meta(&doc, &path, SaveFormat::Aiff, false);
    assert_eq!(chunks(&path).len(), 2, "metadata off: COMM and SSND");
}
