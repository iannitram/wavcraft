use crate::document::WavePeaks;

use super::key::{Key, Miss, fnv1a};

/// Version 04 also stores the source-aligned block runs after a splice.
/// Version 03: the payload is [`WavePeaks`] with level 0 at one entry per `PEAK_BLOCK` (256)
/// samples; 02 had one per 32, so its level 0 is the wrong length. 02 (and 01, which held
/// soundcraft `Peaks`) is a stale miss, rebuilt and replaced by the next store. Other magic is damaged.
pub(super) const MAGIC: &[u8; 8] = b"WCPEAK04";
/// The start every version of the format shares; a file with it but another version is a miss.
const MAGIC_PREFIX: &[u8] = b"WCPEAK";

fn put_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn take_u64(b: &[u8], at: &mut usize) -> Option<u64> {
    let v = u64::from_le_bytes(b.get(*at..*at + 8)?.try_into().ok()?);
    *at += 8;
    Some(v)
}

type EncodedParts<'a> = Vec<(usize, Vec<Vec<(f32, f32)>>, &'a [(usize, usize, usize)])>;

/// The cache file's bytes for `peaks` (one per channel, each of `frames` samples) under `key`.
pub(super) fn encode(key: &Key, frames: u64, peaks: &[WavePeaks]) -> Option<Vec<u8>> {
    let parts: EncodedParts<'_> = peaks
        .iter()
        .map(|p| {
            let (len, levels) = p.to_parts();
            (len, levels, p.layout())
        })
        .collect();
    let payload = postcard::to_stdvec(&parts).ok()?;
    let mut out = Vec::with_capacity(payload.len() + 64);
    out.extend_from_slice(MAGIC);
    put_u64(&mut out, key.size);
    out.extend_from_slice(&key.mtime_ns.to_le_bytes());
    put_u64(&mut out, key.header_hash);
    put_u64(&mut out, peaks.len() as u64);
    put_u64(&mut out, frames);
    put_u64(&mut out, payload.len() as u64);
    put_u64(&mut out, fnv1a(&payload));
    out.extend_from_slice(&payload);
    Some(out)
}

type DecodedParts = Vec<(usize, Vec<Vec<(f32, f32)>>, Vec<(usize, usize, usize)>)>;

/// Parse a cache file's bytes against `key`, `channels` and `frames`.
pub(super) fn decode(bytes: &[u8], key: &Key, channels: usize, frames: u64) -> Result<Vec<WavePeaks>, Miss> {
    if bytes.get(..MAGIC.len()) != Some(MAGIC.as_slice()) {
        // Another version of this format is not damage: it is a miss, rebuilt by the next store.
        return Err(if bytes.starts_with(MAGIC_PREFIX) { Miss::Stale } else { Miss::Corrupt });
    }
    let mut at = MAGIC.len();
    let size = take_u64(bytes, &mut at).ok_or(Miss::Corrupt)?;
    let mtime = bytes.get(at..at + 16).and_then(|b| b.try_into().ok()).map(u128::from_le_bytes).ok_or(Miss::Corrupt)?;
    at += 16;
    let header = take_u64(bytes, &mut at).ok_or(Miss::Corrupt)?;
    let ch = take_u64(bytes, &mut at).ok_or(Miss::Corrupt)?;
    let fr = take_u64(bytes, &mut at).ok_or(Miss::Corrupt)?;
    let len = take_u64(bytes, &mut at).ok_or(Miss::Corrupt)?;
    let sum = take_u64(bytes, &mut at).ok_or(Miss::Corrupt)?;
    let payload = usize::try_from(len).ok().and_then(|n| bytes.get(at..at.checked_add(n)?)).ok_or(Miss::Corrupt)?;
    if fnv1a(payload) != sum {
        return Err(Miss::Corrupt);
    }
    if size != key.size || mtime != key.mtime_ns || header != key.header_hash || ch != channels as u64 || fr != frames {
        return Err(Miss::Stale);
    }
    let parts: DecodedParts = postcard::from_bytes(payload).map_err(|_| Miss::Corrupt)?;
    let peaks: Vec<WavePeaks> =
        parts.into_iter().map(|(len, levels, runs)| WavePeaks::from_layout_parts(len, levels, runs)).collect::<Option<_>>().ok_or(Miss::Corrupt)?;
    if peaks.len() != channels || peaks.iter().any(|p| p.len_samples() as u64 != frames) {
        return Err(Miss::Corrupt);
    }
    Ok(peaks)
}
