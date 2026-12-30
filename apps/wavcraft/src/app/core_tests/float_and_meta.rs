//! Core tests for seed splitting and document metadata persistence.

use crate::app::*;

#[test]
fn split_seed_pulls_the_seed_out() {
    let (seed, rest) = split_seed("freq=440 seed=7 dur=2");
    assert_eq!((seed, rest.as_str()), (Ok(7), "freq=440 dur=2"));
    assert!(split_seed("seed=x").0.is_err());
    assert!(split_seed("dur=2").0.is_ok());
}

struct TempDir(PathBuf);
impl TempDir {
    /// Construct a new instance.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-app-meta-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}
impl Drop for TempDir {
    /// Clean up temporary directory on drop.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_documents_include_meta_starts_from_the_preference_and_the_choice_persists() {
    let temp = TempDir::new("meta-pref");
    let file = temp.0.join("settings.txt");
    let mut settings = Settings { save_include_metadata: false, ..Default::default() };

    // A newly opened document starts from the preference.
    assert!(!starting_include_meta(&settings));

    // Ticking Save As's checkbox (or `SAVE meta=1`) turns it on and keeps it in the settings file.
    keep_include_meta(&mut settings, Some(&file), true).unwrap();
    assert!(settings.save_include_metadata);
    assert!(starting_include_meta(&settings), "the next document starts from the new choice");
    assert!(Settings::load(&file).save_include_metadata, "persisted on");

    // `SAVE meta=0` turns it off again.
    keep_include_meta(&mut settings, Some(&file), false).unwrap();
    assert!(!starting_include_meta(&settings));
    assert!(!Settings::load(&file).save_include_metadata, "persisted off");

    // With no settings folder the choice holds until close, and the caller is told.
    assert!(keep_include_meta(&mut settings, None, true).is_err());
    assert!(settings.save_include_metadata);
}
