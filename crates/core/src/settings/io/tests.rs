use super::Settings;
use crate::tempo::Tempo;
use std::path::{Path, PathBuf};

fn unique_folder(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    std::env::temp_dir().join(format!("wavcraft-q371-{tag}-{}-{nanos}", std::process::id()))
}

#[cfg(unix)]
#[test]
fn q431_symlink_at_predicted_temp_name_keeps_its_target() -> Result<(), String> {
    let folder = unique_folder("q431-symlink");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let victim = folder.join("recording.wav");
    std::fs::write(&victim, b"KEEP-ME-0123456789").map_err(|e| e.to_string())?;
    let before = std::fs::read(&victim).map_err(|e| e.to_string())?;
    assert_eq!(before, b"KEEP-ME-0123456789".to_vec(), "FIXTURE CHECK: victim does not hold the 18 bytes");

    let decoy = folder.join("settings.txt.decoy.tmp");
    std::os::unix::fs::symlink(&victim, &decoy).map_err(|e| e.to_string())?;
    let second = folder.join("settings.txt.retry.tmp");
    let mut calls = 0;
    let settings = Settings { session_folder: Some(PathBuf::from("/w-new")), ..Default::default() };
    let saved = settings.save_with_names(&folder.join("settings.txt"), || {
        calls += 1;
        if calls == 1 { "settings.txt.decoy.tmp".into() } else { "settings.txt.retry.tmp".into() }
    });
    assert!(saved.is_ok(), "save failed: {saved:?}");
    assert_eq!(calls, 2);
    let after = std::fs::read(&victim).map_err(|e| e.to_string())?;
    assert_eq!(after, b"KEEP-ME-0123456789".to_vec());
    assert_eq!(std::fs::read_link(&decoy).map_err(|e| e.to_string())?, victim);
    assert_eq!(
        std::fs::read_to_string(folder.join("settings.txt")).map_err(|e| e.to_string())?,
        "# WavCraft settings. One `key = value` per line.\n# session_folder: where opened files are kept while you work on them (empty: the default).\nsession_folder = /w-new\n"
    );
    assert!(!second.exists());
    let _ = std::fs::remove_dir_all(&folder);
    Ok(())
}

#[test]
fn q431_regular_file_at_predicted_temp_name_is_not_overwritten() -> Result<(), String> {
    let folder = unique_folder("q431-regular");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let decoy = folder.join("settings.txt.decoy.tmp");
    std::fs::write(&decoy, b"KEEP-ME-0123456789").map_err(|e| e.to_string())?;
    let second = folder.join("settings.txt.retry.tmp");
    let mut calls = 0;
    let settings = Settings { session_folder: Some(PathBuf::from("/w-new")), ..Default::default() };
    let saved = settings.save_with_names(&folder.join("settings.txt"), || {
        calls += 1;
        if calls == 1 { "settings.txt.decoy.tmp".into() } else { "settings.txt.retry.tmp".into() }
    });
    assert!(saved.is_ok(), "save failed: {saved:?}");
    assert_eq!(calls, 2);
    assert_eq!(std::fs::read(&decoy).map_err(|e| e.to_string())?, b"KEEP-ME-0123456789");
    let text = std::fs::read_to_string(folder.join("settings.txt")).map_err(|e| e.to_string())?;
    assert_eq!(
        text,
        "# WavCraft settings. One `key = value` per line.\n# session_folder: where opened files are kept while you work on them (empty: the default).\nsession_folder = /w-new\n"
    );
    assert!(!second.exists());
    let _ = std::fs::remove_dir_all(&folder);
    Ok(())
}

#[test]
fn empty_hidden_panels_keep_the_old_file_format() {
    let settings = Settings { session_folder: Some(PathBuf::from("/w-new")), hidden_panels: Vec::new(), ..Default::default() };
    assert_eq!(
        settings.to_text(),
        "# WavCraft settings. One `key = value` per line.\n# session_folder: where opened files are kept while you work on them (empty: the default).\nsession_folder = /w-new\n"
    );
}

#[test]
fn hidden_panels_are_written_and_read_back() {
    let settings = Settings {
        session_folder: Some(PathBuf::from("/w-new")),
        hidden_panels: vec!["history".to_string(), "waveform".to_string()],
        ..Default::default()
    };
    let text = settings.to_text();
    assert_eq!(
        text,
        "# WavCraft settings. One `key = value` per line.\n# session_folder: where opened files are kept while you work on them (empty: the default).\nsession_folder = /w-new\n# hidden_panels: ids of panels hidden in the Window menu, comma separated (empty: all shown).\nhidden_panels = history,waveform\n"
    );
    assert_eq!(Settings::parse(&text), settings);
}

#[test]
fn a_documents_tempo_is_saved_and_read_back() {
    let mut s = Settings::default();
    let doc = Path::new("/tmp/some folder/a song.wav");
    assert_eq!(s.tempo_for(doc), Tempo::default());
    s.set_tempo_for(doc, Tempo::new(93.5, 3, 4).unwrap());
    s.time_display = crate::view::TimeFormat::BarsBeats;
    let back = Settings::parse(&s.to_text());
    assert_eq!(back, s);
    assert_eq!(back.tempo_for(doc), Tempo::new(93.5, 3, 4).unwrap());
    assert_eq!(back.tempo_for(Path::new("/tmp/other.wav")), Tempo::default());
}

#[test]
fn a_bad_tempo_line_is_ignored() {
    let s = Settings::parse("tempo = 5 4/4 /a.wav\ntempo = 120 4/3 /b.wav\ntempo = abc 4/4 /c.wav\ntempo = 120 4/4\ntempo = 100 6/8 /d.wav\n");
    assert_eq!(s.tempos.len(), 1);
    assert_eq!(s.tempo_for(Path::new("/d.wav")), Tempo::new(100.0, 6, 8).unwrap());
}
