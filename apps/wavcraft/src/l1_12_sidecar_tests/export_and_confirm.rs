//! L5.6 transcript export and L1.13 transcribe confirm-protocol tests.

use super::*;

/// L5.6: `TRANSCRIPT export txt|srt <path>` writes the transcript's plain text and SubRip bytes
/// exactly, atomically: no temporary file is left in the folder.
#[test]
fn l5_6_export_writes_the_exact_text_and_srt() {
    let dir = scratch("l5-6-export");
    let wav = dir.join("a.wav");
    write_wav(&wav);
    transcript::save_beside(&wav, &three_words()).expect("write the sidecar");
    let mut app = window(&dir);
    open(&mut app, &wav);
    let (txt, srt) = (dir.join("a.txt"), dir.join("a.srt"));
    assert_eq!(ask(&mut app, &format!("TRANSCRIPT export txt {}", txt.display())), "OK");
    assert_eq!(ask(&mut app, &format!("TRANSCRIPT export srt {}", srt.display())), "OK");
    assert_eq!(std::fs::read(&txt).expect("read a.txt"), b"hello big world\n");
    assert_eq!(std::fs::read(&srt).expect("read a.srt"), b"1\n00:00:01,000 --> 00:00:02,000\nhello big world\n");
    let temps: Vec<String> = std::fs::read_dir(&dir)
        .expect("read the folder")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains("wavcraft-tmp"))
        .collect();
    assert!(temps.is_empty(), "a temporary file was left: {}", temps.join(", "));
}

#[test]
fn l5_6_export_refuses_a_bad_format_and_a_document_with_no_transcript() {
    let dir = scratch("l5-6-refuse");
    let wav = dir.join("a.wav");
    write_wav(&wav);
    let mut app = window(&dir);
    open(&mut app, &wav);
    let out = dir.join("a.txt");
    assert_eq!(ask(&mut app, &format!("TRANSCRIPT export wav {}", out.display())), "ERR TRANSCRIPT export txt|srt <path>");
    assert_eq!(ask(&mut app, "TRANSCRIPT export txt"), "ERR TRANSCRIPT export txt|srt <path>");
    assert!(!out.exists(), "a refused export wrote a file");
    // The open file has no sidecar: there is no transcript to export.
    assert_eq!(ask(&mut app, &format!("TRANSCRIPT export srt {}", out.display())), "ERR the document has no transcript");
    assert!(!out.exists(), "a refused export wrote a file");
}

#[test]
fn l1_13_edit_transcribe_menu_entry_and_confirm_protocol() {
    assert_eq!(menus::bar::TRANSCRIBE.label(), "Transcribe");
    assert!(menus::bar::TRANSCRIBE.offered_in(v1::RELEASE));

    let dir = scratch("l1-13-confirm");
    let wav = dir.join("a.wav");
    write_wav(&wav);
    let mut app = window(&dir);
    open(&mut app, &wav);

    // Before confirmation is requested, confirm= is omitted and confirm yes/no are refused.
    assert_eq!(ask(&mut app, "TRANSCRIPT state"), "OK running=0 words=0");
    assert_eq!(ask(&mut app, "TRANSCRIPT confirm no"), "ERR no model download confirmation pending");
    assert_eq!(ask(&mut app, "TRANSCRIPT confirm maybe"), "ERR TRANSCRIPT confirm yes|no");

    // Simulate a pending download confirmation and decline it via the control channel.
    app.transcript_confirm = Some(true);
    assert_eq!(ask(&mut app, "TRANSCRIPT state"), "OK confirm=1 running=0 words=0");
    assert_eq!(ask(&mut app, "TRANSCRIPT confirm no"), "OK");
    assert_eq!(ask(&mut app, "TRANSCRIPT state"), "OK confirm=0 running=0 words=0");
    assert_eq!(ask(&mut app, "TRANSCRIPT confirm no"), "ERR no model download confirmation pending");
}
