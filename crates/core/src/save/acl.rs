//! The POSIX access list of a file (Linux). With one, the group bits of a file's mode are the
//! list's mask, so the bits alone could give the group more than it had. Other systems keep their
//! lists elsewhere and none is read there.

use std::fs::File;
use std::io;
use std::path::Path;

#[cfg(target_os = "linux")]
const NAME: &str = "system.posix_acl_access";

/// The access list of the file at `path`, or `None` when it has none.
#[cfg(target_os = "linux")]
pub(super) fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    use rustix::io::Errno;
    // The largest value an extended attribute can have.
    let mut list = vec![0; 1 << 16];
    match rustix::fs::getxattr(path, NAME, &mut list[..]) {
        Ok(n) => {
            list.truncate(n);
            Ok(Some(list))
        }
        Err(Errno::NODATA | Errno::OPNOTSUPP | Errno::NOSYS) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Whether `file` has an access list.
#[cfg(target_os = "linux")]
pub(super) fn present(file: &File) -> io::Result<bool> {
    use rustix::io::Errno;
    match rustix::fs::fgetxattr(file, NAME, &mut [0u8; 0][..]) {
        Ok(_) => Ok(true),
        Err(Errno::NODATA | Errno::OPNOTSUPP | Errno::NOSYS) => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Give `file` the access list `list`, or with `None` take away the one its folder gave it.
#[cfg(target_os = "linux")]
pub(super) fn write(file: &File, list: Option<&[u8]>) -> io::Result<()> {
    use rustix::io::Errno;
    match list {
        Some(list) => Ok(rustix::fs::fsetxattr(file, NAME, list, rustix::fs::XattrFlags::empty())?),
        None => match rustix::fs::fremovexattr(file, NAME) {
            Ok(()) | Err(Errno::NODATA | Errno::OPNOTSUPP | Errno::NOSYS) => Ok(()),
            Err(e) => Err(e.into()),
        },
    }
}

/// No list is read here.
#[cfg(not(target_os = "linux"))]
pub(super) fn read(_path: &Path) -> io::Result<Option<Vec<u8>>> {
    Ok(None)
}

/// No list is looked for here.
#[cfg(not(target_os = "linux"))]
pub(super) fn present(_file: &File) -> io::Result<bool> {
    Ok(false)
}

/// No list is written here.
#[cfg(not(target_os = "linux"))]
pub(super) fn write(_file: &File, _list: Option<&[u8]>) -> io::Result<()> {
    Ok(())
}
