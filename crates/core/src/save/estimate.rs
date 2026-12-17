//! Pre-save file size estimation for WAV, AIFF, FLAC, and MP3.

use std::io::{self, Write};

use craft_audio::flac::Encoder as FlacEncoder;

use crate::doc::DocState;
use crate::mp3_options::{Mp3Options, mp3_check};

use super::chunks::{plan_chunks, plan_extra};
use super::headers::{WavHeaderSpec, write_aiff_header, write_header};
use super::{AiffKind, SampleType, SaveFormat, check_flac_params, flac_config, invalid, no_hooks, quantize};

/// A file size worked out before saving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeEstimate {
    pub bytes: u64,
    /// True for PCM (WAV, AIFF): the size is the file's size, from the header writer itself.
    /// False for FLAC, which depends on the audio, and for MP3, whose constant-bit-rate size
    /// leaves out the frame headers and tags of the real file.
    pub exact: bool,
}

/// Counts what is written to it.
struct Counter(u64);

impl Write for Counter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0 += buf.len() as u64;
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The size of a WAV or AIFF save: exact, since it counts the real header writer's output and
/// adds the samples and every chunk a WAV save keeps (the same plan the save writes).
fn pcm_size(doc: &DocState, format: SaveFormat, ty: SampleType, kind: AiffKind) -> io::Result<u64> {
    let (frames, channels, rate) = (doc.len_frames(), doc.channel_count(), doc.sample_rate());
    let mut c = Counter(0);
    match format {
        SaveFormat::Wav => {
            let ch16 = u16::try_from(channels).map_err(|_| invalid("too many channels for WAV"))?;
            // The size the save writes with metadata on (the default; the caller's extra chunks are not counted).
            let (plan, _source) = plan_chunks(doc, ty, true);
            let extra = plan_extra(&plan);
            let mask = crate::channels::usable_mask(doc.source().channel_mask, channels);
            let extensible = (channels > 2 || mask.is_some()).then(|| mask.unwrap_or(0));
            let spec = WavHeaderSpec { channels: ch16, sample_rate: rate, ty, frames, extra, extensible, rf64_over: no_hooks().rf64_over };
            let (data_len, _) = write_header(&mut c, spec)?;
            Ok(c.0 + 8 + data_len + (data_len & 1) + extra)
        }
        SaveFormat::Aiff => {
            let ch16 = i16::try_from(channels).map_err(|_| invalid("too many channels for AIFF"))?;
            let marks = doc.markers().to_aiff_mark().len() as u64;
            let data = write_aiff_header(&mut c, ch16, rate, ty, frames, kind, marks)?;
            Ok(c.0 + data + (data & 1) + marks)
        }
        SaveFormat::Flac | SaveFormat::Vorbis | SaveFormat::Mp3 => Err(invalid("not PCM")),
    }
}

/// How big saving `doc` as `format` with `ty` samples would be: exact for WAV and AIFF, an
/// estimate for FLAC (a few evenly spread blocks are really encoded and the rest is scaled from
/// them), and for MP3 the constant-bit-rate size at 192 kbps ([`estimate_mp3_size`]). Errors are
/// what the save would refuse (too long for AIFF, a type FLAC can't hold).
pub fn estimate_size(doc: &DocState, format: SaveFormat, ty: SampleType, kind: AiffKind) -> io::Result<SizeEstimate> {
    let (frames, channels, rate) = (doc.len_frames(), doc.channel_count(), doc.sample_rate());
    if !format.accepts(ty) {
        return Err(invalid(&format!("{} cannot hold {} samples", format.name(), ty.describe())));
    }
    if format == SaveFormat::Mp3 {
        return estimate_mp3_size(doc, Mp3Options::default());
    }
    if format == SaveFormat::Vorbis {
        return Err(invalid("an Ogg Vorbis size is not known until it is encoded"));
    }
    if format != SaveFormat::Flac {
        return Ok(SizeEstimate { bytes: pcm_size(doc, format, ty, kind)?, exact: true });
    }
    let bits = if ty == SampleType::Int16 { 16 } else { 24 };
    let ch8 = check_flac_params(channels, rate, bits, frames)?;
    let cfg = flac_config(rate, ch8, bits as u8);
    let block_size = usize::from(cfg.block_size);
    let mut enc = FlacEncoder::new(cfg).map_err(|e| invalid(&e.to_string()))?;
    let header_len = enc.header(&[]).len() as u64;
    if frames == 0 {
        return Ok(SizeEstimate { bytes: header_len, exact: false });
    }
    let n = frames.min(block_size as u64);
    let spots = 16u64.min(frames / n).max(1);
    let (mut sampled_frames, mut sampled_bytes) = (0u64, 0u64);
    let mut buf = vec![0f32; n as usize];
    for i in 0..spots {
        let at = if spots == 1 { 0 } else { (frames - n) * i / (spots - 1) };
        let mut block = Vec::with_capacity(channels);
        for ch in 0..channels {
            let got = doc.read(ch, at, &mut buf)?;
            block.push(buf[..got].iter().map(|&x| quantize(x, bits)).collect::<Vec<i32>>());
        }
        let refs: Vec<&[i32]> = block.iter().map(Vec::as_slice).collect();
        let encoded = enc.encode(&refs).map_err(|e| invalid(&e.to_string()))?;
        sampled_bytes += encoded.len() as u64;
        sampled_frames += n;
    }
    sampled_bytes += enc.finish().len() as u64;
    let per_frame = sampled_bytes as f64 / sampled_frames as f64;
    Ok(SizeEstimate { bytes: header_len + (per_frame * frames as f64).round() as u64, exact: false })
}

/// The size of an MP3 save of `doc` with `options` at constant bit rate: bit rate times duration
/// divided by 8, rounded to the nearest byte (`frames · kbps · 125 / rate`). It is an estimate
/// (`exact` is false): the frame headers and tags of the real file are not counted, and the
/// bit rate is not varied. Errors are what the MP3 save would refuse: the sample rate, the
/// channel count or the bit rate. The bit rate is the same for mono and stereo, so the channel
/// count matters only for that check.
pub fn estimate_mp3_size(doc: &DocState, options: Mp3Options) -> io::Result<SizeEstimate> {
    let (frames, channels, rate) = (doc.len_frames(), doc.channel_count(), doc.sample_rate());
    let channels = u16::try_from(channels).map_err(|_| invalid("too many channels for MP3"))?;
    mp3_check(rate, channels, options).map_err(|text| invalid(&text))?;
    // `mp3_check` has accepted the rate, so it is never zero here.
    // Bytes times the rate: frames · kbps · 125, before dividing by the rate.
    let bytes_times_rate = u128::from(frames) * u128::from(options.bitrate_kbps) * 125;
    let bytes = (bytes_times_rate + u128::from(rate) / 2) / u128::from(rate);
    Ok(SizeEstimate { bytes: u64::try_from(bytes).unwrap_or(u64::MAX), exact: false })
}
