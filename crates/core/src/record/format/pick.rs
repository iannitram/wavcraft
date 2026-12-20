use super::RecFormat;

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

impl RecFormat {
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
}
