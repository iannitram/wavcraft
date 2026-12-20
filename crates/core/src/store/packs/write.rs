//! Pack file writes: appending encoded blocks, flushing, and fsyncing.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::store::encoding::{write_f32, write_i16, write_i24};
use crate::store::{BLOCK_FRAMES, BlockHandle, BlockId, BlockRef, Encoding, I24_MAX, I24_MIN, Store, lock};

impl Store {
    /// Push everything written so far to the disk itself (flush, then fsync the pack being
    /// written; a pack that is sealed was synced when it was sealed). After this returns, a
    /// block whose [`Store::append`] has returned survives a crash or a power cut.
    pub fn sync(&self) -> io::Result<()> {
        let mut w = lock(&self.inner.writer);
        let len = w.len;
        if let Some(out) = w.out.as_mut() {
            out.flush()?;
            out.get_ref().sync_data()?;
            w.flushed = len;
        }
        Ok(())
    }

    /// Push buffered writes to the OS (not to the disk: no fsync).
    pub fn flush(&self) -> io::Result<()> {
        let mut w = lock(&self.inner.writer);
        if let Some(out) = w.out.as_mut() {
            out.flush()?;
        }
        w.flushed = w.len;
        Ok(())
    }

    /// Write `samples` (1 to [`BLOCK_FRAMES`] of one channel) as a new [`Encoding::F32`] block.
    /// It can be read as soon as this returns.
    pub fn append(&self, samples: &[f32]) -> io::Result<Arc<BlockHandle>> {
        self.append_encoded(samples.len(), Encoding::F32, &mut |out| write_f32(out, samples))
    }

    /// Write `samples` as a new [`Encoding::I16`] block (half the bytes of `f32`). It reads back
    /// as `v / 32768`.
    pub fn append_i16(&self, samples: &[i16]) -> io::Result<Arc<BlockHandle>> {
        self.append_encoded(samples.len(), Encoding::I16, &mut |out| write_i16(out, samples))
    }

    /// Write `samples`, each of which must fit 24 bits ([`I24_MIN`] to [`I24_MAX`]), as a new
    /// [`Encoding::I24`] block (three quarters the bytes of `f32`). It reads back as
    /// `v / 8388608`.
    pub fn append_i24(&self, samples: &[i32]) -> io::Result<Arc<BlockHandle>> {
        debug_assert!(samples.iter().all(|v| (I24_MIN..=I24_MAX).contains(v)), "a 24-bit sample is out of range");
        self.append_encoded(samples.len(), Encoding::I24, &mut |out| write_i24(out, samples))
    }

    fn append_encoded(
        &self,
        len: usize,
        encoding: Encoding,
        write: &mut dyn FnMut(&mut BufWriter<File>) -> io::Result<()>,
    ) -> io::Result<Arc<BlockHandle>> {
        if len == 0 || len > BLOCK_FRAMES {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("a block holds 1 to {BLOCK_FRAMES} frames, not {len}")));
        }
        let frames = len as u32;
        let bytes = u64::from(frames) * encoding.width();
        let inner = &self.inner;
        let mut w = lock(&inner.writer);
        if inner.max_bytes.is_some_and(|max| inner.written.load(Ordering::Relaxed) + bytes > max) {
            return Err(io::Error::new(io::ErrorKind::StorageFull, "the session store reached its size limit"));
        }
        if w.out.is_none() || w.len + bytes > inner.pack_bytes {
            self.roll_over(&mut w)?;
        }
        let pack = w.pack;
        let byte_offset = w.len;
        let result = match w.out.as_mut() {
            Some(out) => write(out),
            None => Err(io::Error::other("no pack open for writing")),
        };
        if let Err(e) = result {
            // The pack's tail is unknown now: start a fresh pack next time.
            w.out = None;
            return Err(e);
        }
        w.len += bytes;
        inner.written.fetch_add(bytes, Ordering::Relaxed);
        let id = BlockId(inner.next_id.fetch_add(1, Ordering::Relaxed));
        {
            let mut packs = lock(&inner.packs);
            if let Some(p) = packs.get_mut(&pack) {
                p.live += 1;
                p.len = w.len;
            }
        }
        drop(w);
        inner.live_bytes.fetch_add(bytes, Ordering::Relaxed);
        Ok(BlockHandle::new(BlockRef { id, pack, byte_offset, frames, encoding }, self.clone()))
    }
}
