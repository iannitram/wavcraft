use super::read_capped;
use std::io::{ErrorKind, Write};

/// A scratch file in the system temp folder, removed on drop.
struct Scratch(std::path::PathBuf);

impl Scratch {
    /// A file named `name` holding `bytes`.
    fn with(name: &str, bytes: &[u8]) -> Self {
        let path = std::env::temp_dir().join(format!("wavcraft-capped-{}-{name}", std::process::id()));
        let mut f = std::fs::File::create(&path).expect("create scratch file");
        f.write_all(bytes).expect("write scratch file");
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn reads_a_file_at_the_limit_whole() {
    let f = Scratch::with("at-limit", &[7u8; 16]);
    assert_eq!(read_capped(&f.0, 16).expect("at the limit"), vec![7u8; 16]);
}

#[test]
fn rejects_a_file_over_the_limit() {
    let f = Scratch::with("over-limit", &[7u8; 17]);
    assert_eq!(read_capped(&f.0, 16).expect_err("over the limit").kind(), ErrorKind::InvalidData);
}

#[test]
fn a_missing_file_is_not_found() {
    let path = std::env::temp_dir().join(format!("wavcraft-capped-{}-missing", std::process::id()));
    assert_eq!(read_capped(&path, 16).expect_err("missing").kind(), ErrorKind::NotFound);
}

/// `/dev/zero` reports a length of 0 and never ends, so a read without a cap never returns.
#[cfg(target_os = "linux")]
#[test]
fn an_endless_special_file_that_reports_no_length_is_capped() {
    let zero = std::path::Path::new("/dev/zero");
    if !zero.exists() {
        return;
    }
    assert_eq!(read_capped(zero, 1024).expect_err("endless file").kind(), ErrorKind::InvalidData);
}
