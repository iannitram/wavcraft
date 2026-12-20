use std::io;
use std::path::PathBuf;

use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-models-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn lower_hex(value: &str) -> bool {
    value.len() == 64 && value.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

#[test]
fn catalogue_hashes_are_64_hex() {
    assert_eq!(WHISPER_BASE.revision.len(), 40);
    assert!(WHISPER_BASE.revision.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)));
    assert_eq!(WHISPER_BASE.files.len(), 4);
    assert!(WHISPER_BASE.files.iter().all(|file| lower_hex(file.sha256)));
    assert_eq!(
        WHISPER_BASE.files.iter().map(|file| file.name).collect::<Vec<_>>(),
        ["config.json", "generation_config.json", "tokenizer.json", "model.safetensors"]
    );
    assert_eq!(
        WHISPER_BASE.url(&WHISPER_BASE.files[3]),
        format!("https://huggingface.co/openai/whisper-base/resolve/{}/model.safetensors", WHISPER_BASE.revision)
    );
}

#[test]
fn missing_files_reports_absent_entries() {
    let dir = temp_dir("missing");
    assert_eq!(missing_files(&dir, &WHISPER_BASE), vec!["config.json", "generation_config.json", "tokenizer.json", "model.safetensors"]);
    std::fs::write(dir.join("config.json"), b"{}").unwrap();
    assert_eq!(missing_files(&dir, &WHISPER_BASE), vec!["generation_config.json", "tokenizer.json", "model.safetensors"]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_wrong_hash_is_refused() {
    let dir = temp_dir("wrong");
    let path = dir.join("model.bin");
    std::fs::write(&path, b"abd").unwrap();
    let error = verify(&path, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(verify(&dir.join("missing"), "00").is_err_and(|e| e.kind() == io::ErrorKind::NotFound));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_right_hash_passes() {
    let dir = temp_dir("right");
    let path = dir.join("model.bin");
    std::fs::write(&path, b"abc").unwrap();
    let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert!(verify(&path, hash).is_ok());
    assert!(verify(&path, &hash.to_ascii_uppercase()).is_ok());
    std::fs::write(&path, vec![b'a'; 200_000]).unwrap();
    assert!(verify(&path, "2287d207f24a941ff3b56c04c8a25ad56b63e3023207b3bb5b4ac0c9869d74be").is_ok());
    std::fs::remove_dir_all(dir).unwrap();
}
