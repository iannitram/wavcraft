/// Bytes in the header [`super::TakeWriter`] writes (RIFF, `fmt ` of 16 bytes, `data`).
pub const HEADER_BYTES: u64 = 44;

/// What a take is recorded as. Samples are stored as 16-bit or 24-bit integers, or 32-bit float.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecFormat {
    pub rate: u32,
    /// Channels in the take (the number of inputs recorded).
    pub channels: u16,
    pub bits: u16,
    /// Which inputs of the device are recorded (C034): bit `i` is input `i + 1`. 0 means the
    /// first `channels` inputs. Otherwise exactly `channels` bits are set, and the take's
    /// channels are those inputs in ascending order.
    pub inputs: u32,
}

/// The most inputs of one device a take can choose from (bits in [`RecFormat::inputs`]).
pub const MAX_INPUTS: u32 = 32;

/// Which device channels make up the take, in take order. `Copy` and fixed-size, so the audio
/// callback can hold it without allocating.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelPick {
    idx: [u8; 8],
    n: u8,
}

impl ChannelPick {
    /// The device channels (0-based) picked, in take order.
    pub fn indices(&self) -> &[u8] {
        &self.idx[..usize::from(self.n)]
    }

    /// The number of device channels the device must have for this pick.
    pub fn needs_device_channels(&self) -> usize {
        self.indices().iter().map(|i| usize::from(*i) + 1).max().unwrap_or(1)
    }

    /// Copy the picked channels of interleaved device frames (`dev_channels` wide) into `out`
    /// (the take's channels wide). Frames that are cut short read as silence. Returns the
    /// frames written; no allocation, so the audio callback may call it.
    pub fn gather(&self, src: &[f32], dev_channels: usize, out: &mut [f32]) -> usize {
        let n = usize::from(self.n).max(1);
        let dev = dev_channels.max(1);
        let frames = (src.len() / dev).min(out.len() / n);
        for f in 0..frames {
            for (k, i) in self.indices().iter().enumerate() {
                out[f * n + k] = src[f * dev + usize::from(*i)];
            }
        }
        frames
    }
}

impl Default for RecFormat {
    /// 48 kHz, mono, 24-bit: the owner's v1 rule (issue 51).
    fn default() -> Self {
        RecFormat { rate: 48_000, channels: 1, bits: 24, inputs: 0 }
    }
}

impl RecFormat {
    pub const RATES: [u32; 5] = [44_100, 48_000, 88_200, 96_000, 192_000];
    pub const BITS: [u16; 3] = [16, 24, 32];

    pub fn validate(self) -> Result<RecFormat, String> {
        if !(8_000..=192_000).contains(&self.rate) {
            return Err(format!("sample rate {} Hz is outside 8000 to 192000", self.rate));
        }
        if !(1..=8).contains(&self.channels) {
            return Err(format!("{} channels is outside 1 to 8", self.channels));
        }
        if self.inputs != 0 && self.inputs.count_ones() != u32::from(self.channels) {
            return Err(format!("{} inputs chosen for {} channels: they must match", self.inputs.count_ones(), self.channels));
        }
        if !Self::BITS.contains(&self.bits) {
            return Err(format!("{} bits: use 16, 24 or 32 (32 is float)", self.bits));
        }
        Ok(self)
    }

    /// The device channels this take records, in take order.
    pub fn pick(self) -> ChannelPick {
        let mut p = ChannelPick { idx: [0; 8], n: 0 };
        if self.inputs == 0 {
            for i in 0..self.channels.min(8) {
                p.idx[usize::from(i)] = i as u8;
                p.n += 1;
            }
        } else {
            for i in 0..MAX_INPUTS {
                if self.inputs & (1 << i) != 0 && p.n < 8 {
                    p.idx[usize::from(p.n)] = i as u8;
                    p.n += 1;
                }
            }
        }
        p
    }

    /// The inputs (1-based) this take records: `1,2,3,4`.
    pub fn inputs_text(self) -> String {
        self.pick().indices().iter().map(|i| (i + 1).to_string()).collect::<Vec<_>>().join(",")
    }

    /// Choose inputs (1-based numbers). The channels follow the choice; a choice of just the
    /// first N inputs is stored as the default (0).
    pub fn with_inputs(mut self, list: &[u32]) -> Result<RecFormat, String> {
        let mut mask = 0u32;
        for &n in list {
            if !(1..=MAX_INPUTS).contains(&n) {
                return Err(format!("input {n} is outside 1 to {MAX_INPUTS}"));
            }
            mask |= 1 << (n - 1);
        }
        let count = mask.count_ones();
        if count == 0 {
            return Err("choose at least one input".to_string());
        }
        if count > 8 {
            return Err(format!("{count} inputs: a take holds at most 8 channels"));
        }
        self.channels = count as u16;
        self.inputs = if mask == (1u32 << count) - 1 { 0 } else { mask };
        self.validate()
    }

    /// Bytes in one frame (one sample of every channel).
    pub fn block_align(self) -> u64 {
        u64::from(self.channels) * u64::from(self.bits / 8)
    }

    /// Bytes written for each second of the take (the header excluded).
    pub fn bytes_per_second(self) -> u64 {
        self.block_align() * u64::from(self.rate)
    }

    /// `rate=48000 ch=1 bits=24` (any subset, any order; the rest are the defaults).
    pub fn parse_args(text: &str) -> Result<RecFormat, String> {
        let mut f = RecFormat::default();
        let (mut ch_given, mut chosen) = (false, None);
        for word in text.split_whitespace() {
            let (key, value) = word.split_once('=').ok_or_else(|| format!("expected key=value, got {word:?}"))?;
            let bad = |_| format!("{key}: {value:?} is not a number");
            match key {
                "rate" => f.rate = value.parse().map_err(bad)?,
                "ch" | "channels" => {
                    f.channels = value.parse().map_err(bad)?;
                    ch_given = true;
                }
                "inputs" => {
                    let list = value
                        .split(',')
                        .map(|v| v.trim().parse::<u32>().map_err(|_| format!("inputs: {v:?} is not an input number")))
                        .collect::<Result<Vec<_>, _>>()?;
                    chosen = Some(list);
                }
                "bits" => f.bits = value.parse().map_err(bad)?,
                _ => return Err(format!("unknown setting {key:?} (rate, ch, bits, inputs)")),
            }
        }
        if let Some(list) = chosen {
            let want = f.channels;
            f = f.with_inputs(&list)?;
            if ch_given && f.channels != want {
                return Err(format!("ch={want} does not match the {} inputs chosen", f.channels));
            }
        }
        f.validate()
    }

    /// The 44-byte header for a take holding `data_bytes` of audio.
    pub fn header_for(self, data_bytes: u64) -> [u8; HEADER_BYTES as usize] {
        self.header(data_bytes)
    }

    pub(super) fn header(self, data_bytes: u64) -> [u8; HEADER_BYTES as usize] {
        let data = data_bytes.min(u64::from(u32::MAX) - 36) as u32;
        let float = self.bits == 32;
        let mut h = [0u8; HEADER_BYTES as usize];
        h[0..4].copy_from_slice(b"RIFF");
        h[4..8].copy_from_slice(&(36 + data).to_le_bytes());
        h[8..16].copy_from_slice(b"WAVEfmt ");
        h[16..20].copy_from_slice(&16u32.to_le_bytes());
        h[20..22].copy_from_slice(&(if float { 3u16 } else { 1u16 }).to_le_bytes());
        h[22..24].copy_from_slice(&self.channels.to_le_bytes());
        h[24..28].copy_from_slice(&self.rate.to_le_bytes());
        h[28..32].copy_from_slice(&(self.bytes_per_second() as u32).to_le_bytes());
        h[32..34].copy_from_slice(&(self.block_align() as u16).to_le_bytes());
        h[34..36].copy_from_slice(&self.bits.to_le_bytes());
        h[36..40].copy_from_slice(b"data");
        h[40..44].copy_from_slice(&data.to_le_bytes());
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rec_format_parses_and_refuses() {
        assert_eq!(RecFormat::parse_args("").unwrap(), RecFormat { rate: 48_000, channels: 1, bits: 24, inputs: 0 });
        assert_eq!(RecFormat::parse_args("ch=2 bits=16 rate=44100").unwrap(), RecFormat { rate: 44_100, channels: 2, bits: 16, inputs: 0 });
        assert!(RecFormat::parse_args("bits=20").is_err());
        assert!(RecFormat::parse_args("ch=0").is_err());
        assert!(RecFormat::parse_args("rate=5").is_err());
        assert!(RecFormat::parse_args("rate=abc").is_err());
        assert!(RecFormat::parse_args("speed=3").is_err());
        assert_eq!(RecFormat::default().bytes_per_second(), 144_000);
    }

    #[test]
    fn inputs_are_parsed_and_channels_follow_them() {
        let f = RecFormat::parse_args("inputs=1,2,3,4").unwrap();
        assert_eq!((f.channels, f.inputs), (4, 0), "the first four inputs are the default pick");
        let f = RecFormat::parse_args("ch=2 inputs=3,4").unwrap();
        assert_eq!((f.channels, f.inputs, f.inputs_text().as_str()), (2, 0b1100, "3,4"));
        let f = RecFormat::parse_args("inputs=4,2").unwrap();
        assert_eq!(f.inputs_text(), "2,4", "the take's channels are in ascending input order");
        assert_eq!(RecFormat::parse_args("ch=4").unwrap().inputs_text(), "1,2,3,4");
        assert!(RecFormat::parse_args("ch=3 inputs=1,2").is_err(), "ch must match the choice");
        assert!(RecFormat::parse_args("inputs=0").is_err());
        assert!(RecFormat::parse_args("inputs=1,x").is_err());
        assert!(RecFormat::parse_args("inputs=1,2,3,4,5,6,7,8,9").is_err());
        assert!(RecFormat { rate: 48_000, channels: 2, bits: 16, inputs: 0b1 }.validate().is_err());
    }

    /// C034: a subset of a wider device lands in the take's channels in order.
    #[test]
    fn a_subset_of_the_device_inputs_is_gathered_in_order() {
        let fmt = RecFormat::parse_args("inputs=2,4").unwrap();
        let pick = fmt.pick();
        assert_eq!((pick.indices(), pick.needs_device_channels()), (&[1u8, 3][..], 4));
        // Four device channels, three frames: value = frame * 10 + channel.
        let src: Vec<f32> = (0..3).flat_map(|f| (0..4).map(move |c| (f * 10 + c) as f32)).collect();
        let mut out = [0.0f32; 6];
        assert_eq!(pick.gather(&src, 4, &mut out), 3);
        assert_eq!(out, [1.0, 3.0, 11.0, 13.0, 21.0, 23.0]);
        // Output room for two frames only: two frames are gathered, none overrun.
        let mut small = [0.0f32; 4];
        assert_eq!(pick.gather(&src, 4, &mut small), 2);
        // The default pick is the identity on the first channels.
        let id = RecFormat::parse_args("ch=2").unwrap().pick();
        let mut out2 = [0.0f32; 6];
        assert_eq!(id.gather(&src[..12], 4, &mut out2), 3);
        assert_eq!(out2, [0.0, 1.0, 10.0, 11.0, 20.0, 21.0]);
    }
}
