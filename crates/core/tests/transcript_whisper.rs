// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "whisper")]

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use craft_asr::transcribe::{TICKS_PER_SAMPLE, Word as AsrWord, sample_tick, seconds_tick};
use wavcraft_core::io::{self, OpenOptions};
use wavcraft_core::transcript::{
    WhisperEngine, Word, map_asr_words,
    models::{WHISPER_BASE, default_models_dir, model_dir},
    transcribe,
};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-whisper-test-{}-{name}", std::process::id()));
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

fn normalize_words(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || c == '-')
        .map(|token| token.trim_matches(|c: char| !c.is_alphanumeric()).to_ascii_lowercase())
        .filter(|w| !w.is_empty())
        .collect()
}

/// Longest common subsequence count between expected and actual normalized words.
fn words_in_order(expected: &str, actual: &str) -> (usize, usize) {
    let want = normalize_words(expected);
    let got = normalize_words(actual);
    let mut prev = vec![0usize; got.len() + 1];
    for w in &want {
        let mut cur = vec![0usize; got.len() + 1];
        for (j, g) in got.iter().enumerate() {
            cur[j + 1] = if w == g { prev[j] + 1 } else { cur[j].max(prev[j + 1]) };
        }
        prev = cur;
    }
    (prev[got.len()], want.len())
}

fn resolve_model_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("WAVCRAFT_MODELS_DIR").filter(|d| !d.is_empty()) {
        let root = PathBuf::from(dir);
        if root.join("config.json").is_file() {
            return root;
        }
        return model_dir(&root, &WHISPER_BASE);
    }
    model_dir(&default_models_dir(), &WHISPER_BASE)
}

#[test]
fn missing_model_files_return_not_found() {
    let dir = TempDir::new("missing");
    let err = WhisperEngine::load(&dir.0).err().expect("empty dir must fail");
    assert_eq!(err.kind(), ErrorKind::NotFound);
    let msg = err.to_string();
    for file in WHISPER_BASE.files {
        assert!(msg.contains(file.name), "missing file {} not named in {msg}", file.name);
    }

    for file in WHISPER_BASE.files.iter().take(3) {
        std::fs::write(dir.0.join(file.name), b"{}").unwrap();
    }
    let partial_err = WhisperEngine::load(&dir.0).err().expect("partial dir must fail");
    assert_eq!(partial_err.kind(), ErrorKind::NotFound);
    assert!(partial_err.to_string().contains("model.safetensors"), "{partial_err}");
}

#[test]
fn mismatched_model_files_return_invalid_data() {
    let dir = TempDir::new("corrupt");
    for file in WHISPER_BASE.files {
        std::fs::write(dir.0.join(file.name), b"{}").unwrap();
    }
    let err = WhisperEngine::load(&dir.0).err().expect("corrupt files must fail verification");
    assert_eq!(err.kind(), ErrorKind::InvalidData);
}

#[test]
fn maps_asr_words_from_ticks_to_16k_samples() {
    let mut clamped_start = AsrWord::new("world!", sample_tick(0), sample_tick(24_000));
    clamped_start.start.0 = -TICKS_PER_SAMPLE;
    let mut rounded_start = AsrWord::new("rounded", sample_tick(0), sample_tick(32_000));
    rounded_start.start.0 = TICKS_PER_SAMPLE * 30_000 + TICKS_PER_SAMPLE / 2;

    let input = vec![
        AsrWord::new("  Hello, ", sample_tick(1_000), seconds_tick(0.5)),
        AsrWord::new("   ", seconds_tick(0.5), seconds_tick(0.6)),
        AsrWord::new("backwards", seconds_tick(1.0), seconds_tick(0.8)),
        AsrWord::new("zero-len", sample_tick(16_000), sample_tick(16_000)),
        clamped_start,
        rounded_start,
    ];
    let mapped = map_asr_words(&input);
    assert_eq!(
        mapped,
        vec![
            Word { text: "Hello,".to_string(), start: 1_000, end: 8_000 },
            Word { text: "world!".to_string(), start: 0, end: 24_000 },
            Word { text: "rounded".to_string(), start: 30_001, end: 32_000 },
        ]
    );
}

#[test]
fn word_order_matcher_counts_ordered_hits() {
    assert_eq!(words_in_order("One, two three-four!", "one two extra three four"), (4, 4));
    assert_eq!(words_in_order("one two three", "three two one"), (1, 3));
}

#[test]
#[ignore = "needs downloaded whisper-base model files and WAVCRAFT_SPEECH_CLIP / WAVCRAFT_SPEECH_TEXT"]
fn whisper_transcribes_the_known_clip() {
    let clip = std::env::var_os("WAVCRAFT_SPEECH_CLIP").map(PathBuf::from).expect("set WAVCRAFT_SPEECH_CLIP to a speech audio file");
    let expected = std::env::var("WAVCRAFT_SPEECH_TEXT").expect("set WAVCRAFT_SPEECH_TEXT to the expected transcript text");
    assert!(Path::new(&clip).is_file(), "WAVCRAFT_SPEECH_CLIP does not exist: {}", clip.display());

    let models_path = resolve_model_dir();
    let mut engine = WhisperEngine::load(&models_path).unwrap_or_else(|e| panic!("failed to load whisper-base from {}: {e}", models_path.display()));

    let session_dir = TempDir::new("known-clip");
    let open_opts = OpenOptions { sessions_root: Some(session_dir.0.clone()), ..OpenOptions::default() };
    let doc = io::open(&clip, &open_opts, &mut |_| {}, &AtomicBool::new(false)).expect("open speech clip");

    let transcript =
        transcribe(&doc, &mut engine, &AtomicBool::new(false), &mut |_| {}).expect("transcribe clip").expect("transcription should not be cancelled");
    transcript.check().expect("valid transcript");

    let actual: String = transcript.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    let (matched, total) = words_in_order(&expected, &actual);
    assert!(total > 0, "WAVCRAFT_SPEECH_TEXT has no words");
    assert!(
        matched * 10 >= total * 9,
        "expected at least 9 of every 10 words in order, matched {matched}/{total}\nactual: {actual}\nexpected: {expected}"
    );
}
