//! Bounded-memory SHA-256 verification for speech model files.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use sha2::{Digest, Sha256};

/// Verify a file's SHA-256, reading it in bounded 64 KiB pieces.
pub fn verify(path: &Path, sha256: &str) -> io::Result<()> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    let actual = format!("{:x}", hash.finalize());
    if actual.eq_ignore_ascii_case(sha256) { Ok(()) } else { Err(bad(format!("{} has SHA-256 {actual}; expected {sha256}", path.display()))) }
}

fn bad(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
