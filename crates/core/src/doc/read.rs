use std::collections::HashSet;
use std::io;
use std::sync::Arc;

use soundcraft_audio_io::AudioBuffer;

use crate::store::{BLOCK_FRAMES, BlockId, Store};

use super::{Channel, DocState, SourceFormat};

impl DocState {
    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn source(&self) -> &Arc<SourceFormat> {
        &self.source
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn channel(&self, ch: usize) -> Option<&Arc<Channel>> {
        self.channels.get(ch)
    }

    pub fn channels(&self) -> &[Arc<Channel>] {
        &self.channels
    }

    /// Length in frames (every channel has it).
    pub fn len_frames(&self) -> u64 {
        self.channels.first().map_or(0, |c| c.len())
    }

    pub fn piece_count(&self, ch: usize) -> usize {
        self.channels.get(ch).map_or(0, |c| c.piece_count())
    }

    /// Bytes of the distinct blocks this state uses, each block counted once, whole, and the
    /// zero block as 0.
    pub fn disk_bytes_referenced(&self) -> u64 {
        let mut seen: HashSet<BlockId> = HashSet::new();
        let mut bytes = 0;
        for ch in &self.channels {
            for p in ch.pieces() {
                let b = p.block().block();
                if !b.is_zero() && seen.insert(b.id) {
                    bytes += b.disk_bytes();
                }
            }
        }
        bytes
    }

    /// Copy frames of channel `ch` from `start` into `out`. Returns how many were read: all of
    /// `out` unless the document ends first (then fewer; 0 at or past the end). An error for a
    /// channel that doesn't exist or a store read that fails.
    pub fn read(&self, ch: usize, start: u64, out: &mut [f32]) -> io::Result<usize> {
        let channel = self.channels.get(ch).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, format!("no channel {ch}")))?;
        channel.read(&self.store, start, out)
    }

    /// [`read`](Self::read) for every channel at once: `out` holds one buffer per channel, all
    /// the same length. Returns the frames read.
    pub fn read_frames(&self, start: u64, out: &mut [&mut [f32]]) -> io::Result<usize> {
        if out.len() != self.channels.len() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("{} buffers for {} channels", out.len(), self.channels.len())));
        }
        let mut frames = usize::MAX;
        for (ch, buf) in out.iter_mut().enumerate() {
            frames = frames.min(self.read(ch, start, buf)?);
        }
        Ok(if out.is_empty() { 0 } else { frames })
    }

    /// The whole document as one in-memory buffer. **Temporary** (task 03 → 05): the app still
    /// wants whole-channel buffers until its views read through [`read`](Self::read). For three
    /// hours of stereo this is 4.1 GB, which is what task 05 removes.
    pub fn to_audio_buffer(&self) -> io::Result<AudioBuffer> {
        let frames = usize::try_from(self.len_frames()).map_err(|_| io::Error::other("document too long for one buffer"))?;
        let mut channels = Vec::with_capacity(self.channels.len());
        for ch in 0..self.channels.len() {
            let mut samples = Vec::new();
            samples.try_reserve_exact(frames).map_err(|_| io::Error::new(io::ErrorKind::OutOfMemory, "no memory for the whole document"))?;
            samples.resize(frames, 0.0);
            for (i, chunk) in samples.chunks_mut(BLOCK_FRAMES).enumerate() {
                self.read(ch, (i * BLOCK_FRAMES) as u64, chunk)?;
            }
            channels.push(samples);
        }
        Ok(AudioBuffer { sample_rate: self.sample_rate, channels })
    }
}
