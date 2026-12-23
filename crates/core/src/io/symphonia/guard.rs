//! Size checks before symphonia reads a file. Its MP4, CAF, FLAC, Ogg and WAV readers reserve
//! whatever a table, a cookie, a packet or a tag claims, and a failed allocation aborts the
//! process: `catch_unwind` cannot help. The file is walked with seeks, never loaded.

mod caf;
mod flac;
mod mp4;
mod ogg;
mod riff;
mod tags;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_tags;

use std::io::{self, BufReader, Read, Seek, SeekFrom};

use symphonia::core::codecs::{CODEC_TYPE_ALAC, CodecParameters};

use super::super::{OpenError, malformed};

/// How far symphonia's probe looks for a format marker, counted again after each ID3v2 tag.
const PROBE_LIMIT: u64 = 1 << 20;

/// The most frames one packet may declare: decoders reserve a packet's frames up front, and ALAC
/// and PCM in MP4 take that number from the file (encoders use 4096).
const MAX_PACKET_FRAMES: u64 = 1 << 20;

/// The second byte of each MPEG audio and ADTS marker symphonia registers (the first is `0xFF`).
const MPEG_MARKERS: [u8; 19] = [0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xfa, 0xfb, 0xfc, 0xfd, 0xfe, 0xff];

/// Random access to a file's bytes through one small buffer.
struct Bytes<R> {
    reader: BufReader<R>,
    pos: u64,
    len: u64,
}

impl<R: Read + Seek> Bytes<R> {
    /// Read `source`, `len` bytes long, from its start.
    fn new(mut source: R, len: u64) -> io::Result<Self> {
        source.seek(SeekFrom::Start(0))?;
        Ok(Bytes { reader: BufReader::new(source), pos: 0, len })
    }

    /// The `N` bytes at `at`, or `None` when they run past the end of the file.
    fn read<const N: usize>(&mut self, at: u64) -> io::Result<Option<[u8; N]>> {
        let mut out = [0u8; N];
        Ok(self.fill(at, &mut out)?.then_some(out))
    }

    /// Fill `out` from `at`; `false`, reading nothing, when that runs past the end of the file.
    fn fill(&mut self, at: u64, out: &mut [u8]) -> io::Result<bool> {
        let n = out.len() as u64;
        if at.checked_add(n).is_none_or(|end| end > self.len) {
            return Ok(false);
        }
        let step = i64::try_from(i128::from(at) - i128::from(self.pos)).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        self.reader.seek_relative(step)?;
        self.pos = at;
        self.reader.read_exact(out)?;
        self.pos = at + n;
        Ok(true)
    }

    /// The big-endian `u32` at `at`.
    fn be_u32(&mut self, at: u64) -> io::Result<Option<u32>> {
        Ok(self.read(at)?.map(u32::from_be_bytes))
    }

    /// The big-endian `u64` at `at`.
    fn be_u64(&mut self, at: u64) -> io::Result<Option<u64>> {
        Ok(self.read(at)?.map(u64::from_be_bytes))
    }

    /// How many bytes the file holds from `at` on.
    fn left(&self, at: u64) -> u64 {
        self.len.saturating_sub(at)
    }
}

/// A container whose reader reserves room from sizes in the file, and where it starts.
#[derive(Debug, PartialEq, Eq)]
enum Container {
    Mp4(u64),
    Caf(u64),
    Flac(u64),
    Ogg(u64),
    Wav(u64),
}

/// The container symphonia's probe picks, if it is one to check. The probe takes the first marker
/// of any format, so the scan stops at the others too: bytes that look like a container inside an
/// MP3 are not one. ID3v2 tags are stepped over, as the probe does.
fn first_container<R: Read + Seek>(b: &mut Bytes<R>) -> io::Result<Option<Container>> {
    let (mut at, mut limit) = (0u64, PROBE_LIMIT);
    while at < limit {
        let Some(window) = b.read::<4>(at)? else { return Ok(None) };
        match &window {
            // `ftyp` follows its atom's size.
            b"ftyp" => return Ok(Some(Container::Mp4(at.saturating_sub(4)))),
            b"caff" => return Ok(Some(Container::Caf(at))),
            b"fLaC" => return Ok(Some(Container::Flac(at))),
            b"OggS" => return Ok(Some(Container::Ogg(at))),
            b"RIFF" => return Ok(Some(Container::Wav(at))),
            b"FORM" | b"\x1A\x45\xDF\xA3" => return Ok(None),
            [0xff, second, ..] if MPEG_MARKERS.contains(second) => return Ok(None),
            [b'I', b'D', b'3', _] => {
                let Some(size) = b.read::<4>(at + 6)? else { return Ok(None) };
                at += 10 + size.iter().fold(0u64, |n, x| (n << 7) | u64::from(x & 0x7f));
                limit = at.saturating_add(PROBE_LIMIT);
            }
            _ => at += 1,
        }
    }
    Ok(None)
}

/// Refuse the file `source`, `len` bytes long, if symphonia would reserve more for it than the
/// file can hold. `source` is left at its start.
pub(crate) fn check_container<R: Read + Seek>(mut source: R, len: u64) -> Result<(), OpenError> {
    let mut b = Bytes::new(&mut source, len)?;
    match first_container(&mut b)? {
        Some(Container::Mp4(at)) => mp4::check(&mut b, at)?,
        Some(Container::Caf(at)) => caf::check(&mut b, at)?,
        Some(Container::Flac(at)) => flac::check(&mut b, at)?,
        Some(Container::Ogg(at)) => ogg::check(&mut b, at)?,
        Some(Container::Wav(at)) => riff::check(&mut b, at)?,
        None => {}
    }
    drop(b);
    source.seek(SeekFrom::Start(0))?;
    Ok(())
}

/// Refuse a track whose packets declare more frames than any codec uses, before its decoder
/// reserves room for one.
pub(super) fn check_packet_frames(params: &CodecParameters) -> Result<(), OpenError> {
    // The ALAC cookie starts with its frame length.
    let cookie = params.extra_data.as_deref().filter(|_| params.codec == CODEC_TYPE_ALAC).and_then(|d| d.first_chunk::<4>());
    let alac = cookie.map(|c| u64::from(u32::from_be_bytes(*c)));
    if params.max_frames_per_packet.into_iter().chain(alac).any(|n| n > MAX_PACKET_FRAMES) {
        return Err(malformed("the file declares packets far longer than any codec uses"));
    }
    Ok(())
}
