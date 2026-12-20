mod header;
mod parse;
mod pick;

#[cfg(test)]
mod tests;

pub use header::HEADER_BYTES;
pub use pick::{ChannelPick, MAX_INPUTS};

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

    /// Bytes in one frame (one sample of every channel).
    pub fn block_align(self) -> u64 {
        u64::from(self.channels) * u64::from(self.bits / 8)
    }

    /// Bytes written for each second of the take (the header excluded).
    pub fn bytes_per_second(self) -> u64 {
        self.block_align() * u64::from(self.rate)
    }
}
