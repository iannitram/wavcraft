//! Size checks on the MP4 atoms symphonia reserves memory for: sample tables, sample sizes, and
//! the handler name and tags it reads whole.

use std::io::{self, Read, Seek};

use super::super::super::{OpenError, malformed};
use super::Bytes;

/// Which atom's children are being walked.
#[derive(Clone, Copy)]
enum Level {
    Top,
    Moov,
    Trak,
    Mdia,
    Minf,
    Stbl,
    Udta,
    Meta,
    Ilst,
    Tag,
}

/// Refuse the MP4 whose top-level atoms start at `at` if a table or an atom read whole claims more
/// than it can hold.
pub(super) fn check<R: Read + Seek>(b: &mut Bytes<R>, at: u64) -> Result<(), OpenError> {
    let end = b.len;
    atoms(b, at, end, Level::Top)
}

/// The error for an atom that claims more than there is.
fn too_large(what: &str) -> OpenError {
    malformed(format!("the MP4 {what} is larger than the file"))
}

/// Check the atoms in `pos..end`, descending where symphonia does. The walk of a container stops
/// at a header symphonia refuses, or at an atom that runs past the container.
fn atoms<R: Read + Seek>(b: &mut Bytes<R>, mut pos: u64, end: u64, level: Level) -> Result<(), OpenError> {
    while pos < end {
        let (Some(size), Some(kind)) = (b.be_u32(pos)?, b.read::<4>(pos + 4)?) else { return Ok(()) };
        let (head, len) = match size {
            // No data of its own; the next atom starts at the container's end.
            0 => (8, 0),
            1 => (16, b.be_u64(pos + 8)?.unwrap_or(0)),
            n => (8, u64::from(n)),
        };
        if size != 0 && len < head {
            return Ok(());
        }
        let body = pos + head;
        let atom_end = if size == 0 { end } else { pos.saturating_add(len) };
        let inner = atom_end.min(b.len);
        // An atom of size 0 has no children for symphonia, but its tables are read all the same.
        let children = if size == 0 { body } else { inner };
        match (level, &kind) {
            (Level::Top, b"moov") => atoms(b, body, children, Level::Moov)?,
            (Level::Top | Level::Udta, b"meta") => atoms(b, body + 4, children, Level::Meta)?,
            (Level::Moov, b"trak") => atoms(b, body, children, Level::Trak)?,
            (Level::Moov, b"udta") => atoms(b, body, children, Level::Udta)?,
            (Level::Trak, b"mdia") => atoms(b, body, children, Level::Mdia)?,
            (Level::Mdia, b"minf") => atoms(b, body, children, Level::Minf)?,
            (Level::Minf, b"stbl") => atoms(b, body, children, Level::Stbl)?,
            (Level::Meta, b"ilst") => atoms(b, body, children, Level::Ilst)?,
            (Level::Ilst, _) => atoms(b, body, children, Level::Tag)?,
            (Level::Stbl, b"stts" | b"co64") => table(b, body + 4, 8, inner)?,
            (Level::Stbl, b"stsc") => table(b, body + 4, 12, inner)?,
            (Level::Stbl, b"stco") => table(b, body + 4, 4, inner)?,
            (Level::Stbl, b"stsz") => sample_sizes(b, body, inner)?,
            (Level::Mdia, b"hdlr") | (Level::Tag, b"data" | b"name" | b"mean") if atom_end > b.len => {
                return Err(too_large(&format!("`{}` atom", String::from_utf8_lossy(&kind))));
            }
            _ => {}
        }
        pos = atom_end;
    }
    Ok(())
}

/// A table's entries, counted by the number at `count`, must fit in its atom, which ends at `end`:
/// symphonia reserves room for all of them before it reads one. (It refuses a table that overruns
/// its atom too, but only after that.)
fn table<R: Read + Seek>(b: &mut Bytes<R>, count: u64, entry: u64, end: u64) -> Result<(), OpenError> {
    let Some(n) = b.be_u32(count)? else { return Ok(()) };
    if u64::from(n) * entry > end.saturating_sub(count + 4) {
        return Err(too_large("sample table"));
    }
    Ok(())
}

/// Every sample must fit in the file: symphonia reads each one into a buffer of its size.
fn sample_sizes<R: Read + Seek>(b: &mut Bytes<R>, body: u64, end: u64) -> Result<(), OpenError> {
    let (Some(all), Some(count)) = (b.be_u32(body + 4)?, b.be_u32(body + 8)?) else { return Ok(()) };
    if all != 0 {
        return if u64::from(all) > b.len { Err(too_large("sample")) } else { Ok(()) };
    }
    table(b, body + 8, 4, end)?;
    for i in 0..u64::from(count) {
        let size = b.be_u32(body + 12 + i * 4)?.ok_or_else(|| io::Error::from(io::ErrorKind::UnexpectedEof))?;
        if u64::from(size) > b.len {
            return Err(too_large("sample"));
        }
    }
    Ok(())
}
