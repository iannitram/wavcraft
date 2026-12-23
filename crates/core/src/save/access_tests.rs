//! A file system that refuses to set bits or a list fails a save only when going on would let
//! more people read the file.

use std::cell::Cell;
use std::io::{self, ErrorKind};

use super::{Access, give};

/// A file whose file system refuses with the errors given.
#[derive(Default)]
struct Fake {
    mode: Cell<u32>,
    chmods: Cell<u32>,
    no_chmod: Option<ErrorKind>,
    no_list: Option<ErrorKind>,
    listed: bool,
}

impl Access for Fake {
    fn mode(&self) -> io::Result<u32> {
        Ok(self.mode.get())
    }

    fn set_mode(&self, mode: u32) -> io::Result<()> {
        self.chmods.set(self.chmods.get() + 1);
        match self.no_chmod {
            Some(kind) => Err(kind.into()),
            None => {
                self.mode.set(mode);
                Ok(())
            }
        }
    }

    fn set_list(&self, _list: Option<&[u8]>) -> io::Result<()> {
        self.no_list.map_or(Ok(()), |kind| Err(kind.into()))
    }

    fn has_list(&self) -> io::Result<bool> {
        Ok(self.listed)
    }
}

/// A file with bits `mode`.
fn fake(mode: u32) -> Fake {
    Fake { mode: Cell::new(mode), ..Fake::default() }
}

#[test]
fn bits_already_right_are_not_set_again() {
    let file = Fake { no_chmod: Some(ErrorKind::Other), ..fake(0o755) };
    give(&file, 0o755, None, Some(0o755)).unwrap();
    assert_eq!(file.chmods.get(), 0);
}

#[test]
fn a_refused_chmod_passes_when_the_file_is_no_more_readable() {
    for kind in [ErrorKind::PermissionDenied, ErrorKind::Unsupported] {
        // Narrower than wanted, and a shared folder's fixed bits that the original had too.
        for (now, mode, original) in [(0o600, 0o644, Some(0o644)), (0o755, 0o600, Some(0o755)), (0o600, 0o640, None)] {
            let file = Fake { no_chmod: Some(kind), ..fake(now) };
            give(&file, mode, None, original).unwrap();
            assert_eq!(file.mode.get(), now);
        }
    }
}

#[test]
fn a_refused_chmod_that_leaves_the_file_more_readable_is_an_error() {
    for (now, mode, original) in [(0o644, 0o600, Some(0o600)), (0o640, 0o600, None), (0o755, 0o700, Some(0o700))] {
        let file = Fake { no_chmod: Some(ErrorKind::PermissionDenied), ..fake(now) };
        let e = give(&file, mode, None, original).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::PermissionDenied, "{now:o}");
    }
    let broken = Fake { no_chmod: Some(ErrorKind::Other), ..fake(0o600) };
    assert!(give(&broken, 0o644, None, Some(0o644)).is_err(), "not a refusal");
}

#[test]
fn a_refused_list_leaves_only_the_owner_in() {
    let file = Fake { no_list: Some(ErrorKind::Unsupported), ..fake(0o600) };
    give(&file, 0o640, Some(b"list"), None).unwrap();
    assert_eq!(file.mode.get(), 0o600);
    // A list the folder gave that cannot be taken away: its mask goes to nothing.
    let inherited = Fake { no_list: Some(ErrorKind::PermissionDenied), listed: true, ..fake(0o600) };
    give(&inherited, 0o640, None, Some(0o640)).unwrap();
    assert_eq!(inherited.mode.get(), 0o600);
    // Nothing there to take away: the bits are kept as they were.
    let none = Fake { no_list: Some(ErrorKind::PermissionDenied), ..fake(0o600) };
    give(&none, 0o640, None, Some(0o640)).unwrap();
    assert_eq!(none.mode.get(), 0o640);
    let broken = Fake { no_list: Some(ErrorKind::StorageFull), ..fake(0o600) };
    assert!(give(&broken, 0o640, Some(b"list"), None).is_err());
}

#[test]
fn the_systems_refusals_are_known() {
    use rustix::io::Errno;
    for errno in [Errno::PERM, Errno::ACCESS, Errno::OPNOTSUPP, Errno::NOTSUP, Errno::NOSYS, Errno::INVAL] {
        assert!(super::refused(&io::Error::from(errno)), "{errno:?}");
    }
    assert!(!super::refused(&io::Error::from(Errno::IO)));
}
