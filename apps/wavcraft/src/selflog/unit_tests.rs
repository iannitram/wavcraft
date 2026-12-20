use std::fs::{self, File};

use craft_log::filter::Filter;

use super::APP;
use super::file_log::FileLog;
use super::rotation::open_fresh;

#[test]
fn a_new_log_each_start_keeps_the_two_before_it() {
    let dir = std::env::temp_dir().join(format!("wavcraft-log-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for run in 1..=4 {
        let path = open_fresh(&dir);
        assert!(path.is_ok(), "run {run}: {path:?}");
        if let Ok(path) = path {
            assert!(fs::write(&path, format!("run {run}")).is_ok());
        }
    }
    let read = |n: &str| fs::read_to_string(dir.join(n)).unwrap_or_default();
    assert_eq!((read("wavcraft.log"), read("wavcraft.1.log"), read("wavcraft.2.log")), ("run 4".into(), "run 3".into(), "run 2".into()));
    assert!(!dir.join("wavcraft.3.log").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_info_line_is_on_disk_while_the_program_still_runs() {
    use log::Log;
    let path = std::env::temp_dir().join(format!("wavcraft-log-flush-test-{}.log", std::process::id()));
    let file = File::create(&path);
    assert!(file.is_ok(), "{file:?}");
    let Ok(file) = file else { return };
    let logger = FileLog::new(Filter::parse(APP.default_filter), file);
    logger.log(&log::Record::builder().level(log::Level::Info).target("wavcraft").args(format_args!("opened a file")).build());
    // No flush, no drop: the logger is still alive, as in a running app.
    let on_disk = fs::read_to_string(&path).unwrap_or_default();
    assert!(on_disk.contains("INFO") && on_disk.contains("opened a file"), "{on_disk:?}");
    drop(logger);
    let _ = fs::remove_file(&path);
}

#[test]
fn the_log_folder_is_made_with_its_missing_parents() {
    let dir = std::env::temp_dir().join(format!("wavcraft-log-parents-{}", std::process::id())).join("AppData/Roaming/wavcraft/logs");
    let _ = fs::remove_dir_all(dir.ancestors().nth(3).unwrap_or(&dir));
    let path = open_fresh(&dir);
    assert!(path.as_ref().is_ok_and(|p| p.parent() == Some(dir.as_path())), "{path:?}");
    assert!(dir.is_dir());
    let _ = fs::remove_dir_all(dir.ancestors().nth(3).unwrap_or(&dir));
}

#[test]
fn the_startup_line_names_the_version_the_os_and_the_commit() {
    let line = APP.build_line();
    assert!(line.contains(env!("CARGO_PKG_VERSION")), "{line}");
    assert!(line.contains(env!("WAVCRAFT_COMMIT")), "{line}");
    assert!(line.contains(std::env::consts::OS), "{line}");
}

#[test]
fn our_crates_log_info_and_others_warn_by_default() {
    let f = Filter::parse(APP.default_filter);
    assert_eq!(f.level_for("wavcraft_core::store"), log::LevelFilter::Info);
    assert_eq!(f.level_for("wavcraft"), log::LevelFilter::Info);
    assert_eq!(f.level_for("wgpu_core::device"), log::LevelFilter::Warn);
}
