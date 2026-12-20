use super::RecFormat;

/// Bytes in the header [`super::super::TakeWriter`] writes (RIFF, `fmt ` of 16 bytes, `data`).
pub const HEADER_BYTES: u64 = 44;

impl RecFormat {
    /// The 44-byte header for a take holding `data_bytes` of audio.
    pub fn header_for(self, data_bytes: u64) -> [u8; HEADER_BYTES as usize] {
        self.header(data_bytes)
    }

    pub(in super::super) fn header(self, data_bytes: u64) -> [u8; HEADER_BYTES as usize] {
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
