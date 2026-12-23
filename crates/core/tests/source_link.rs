//! Roadmap A326: the link from a mixed-down file back to its session, kept in one INFO tag of
//! the file's metadata. Core only: no file is written here.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use wavcraft_core::meta::source_link::SourceLink;
use wavcraft_core::meta::{Bext, InfoTags, Metadata};

#[path = "source_link/metadata_io.rs"]
mod metadata_io;
#[path = "source_link/new_and_encode.rs"]
mod new_and_encode;
#[path = "source_link/parse.rs"]
mod parse;

const AT: u64 = 1_700_000_000;

/// Build a sample `SourceLink` with all fields populated.
fn link() -> SourceLink {
    SourceLink::new("/home/user/Music/Song Mix.wcs", "Song Mix", Some("clip-7"), AT).unwrap()
}

/// Build a `Metadata` fixture with BEXT, INFO, iXML, and channel names populated.
fn busy_meta() -> Metadata {
    Metadata {
        bext: Some(Bext {
            description: "take 3".to_string(),
            originator: "wavcraft".to_string(),
            time_reference: 480_000,
            tail: vec![1, 2, 3],
            coding_history: "A=PCM\r\n".to_string(),
            ..Bext::default()
        }),
        info: InfoTags(vec![(*b"INAM", b"Song".to_vec()), (*b"ICMT", b"first".to_vec()), (*b"ISFT", b"WavCraft".to_vec())]),
        info_edited: false,
        ixml: Some(b"<BWFXML></BWFXML>\0\0".to_vec()),
        chnames: vec!["L".to_string(), "R".to_string()],
        chnames_edited: false,
        xmp: None,
        xmp_problem: None,
        xmp_edited: false,
    }
}
