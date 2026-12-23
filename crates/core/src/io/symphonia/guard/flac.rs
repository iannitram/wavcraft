//! FLAC: the comment and picture blocks before the audio.

use std::io::{Read, Seek};

use super::super::super::OpenError;
use super::Bytes;
use super::tags::{check_comment, check_picture};

/// Check the metadata blocks of the FLAC stream whose marker is at `at`, one block at a time.
pub(super) fn check<R: Read + Seek>(b: &mut Bytes<R>, at: u64) -> Result<(), OpenError> {
    let mut at = at + 4;
    while let Some([kind, len @ ..]) = b.read::<4>(at)? {
        let len = u32::from_be_bytes([0, len[0], len[1], len[2]]);
        at += 4;
        let parse = match kind & 0x7f {
            4 => Some(check_comment as fn(&[u8]) -> Result<(), OpenError>),
            6 => Some(check_picture as fn(&[u8]) -> Result<(), OpenError>),
            _ => None,
        };
        if let Some(parse) = parse {
            // A block's length is 24 bits: at most 16 MiB, and no more than the file holds.
            let mut block = vec![0; u64::from(len).min(b.left(at)) as usize];
            if b.fill(at, &mut block)? {
                parse(&block)?;
            }
        }
        if kind & 0x80 != 0 {
            break;
        }
        at += u64::from(len);
    }
    Ok(())
}
