//! Pack file reads, appends, rollover, sealing, and block release.

use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::cache::{CacheKey, SPARE_BUFFERS, Samples};
use super::encoding::{decode_ints, read_exact_at, write_f32, write_i16, write_i24};
use super::{BLOCK_FRAMES, BlockHandle, BlockId, BlockRef, Encoding, I24_MAX, I24_MIN, Pack, Store, Writer, lock};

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

    /// Seal the pack being written and start the next one.
    fn roll_over(&self, w: &mut Writer) -> io::Result<()> {
        if let Some(mut out) = w.out.take() {
            // Flush errors are reported, but the pack is sealed either way.
            let flushed = out.flush().and_then(|()| out.get_ref().sync_data());
            w.flushed = w.len;
            drop(out);
            self.seal(w.pack);
            flushed?;
        } else if w.pack != 0 {
            self.seal(w.pack);
        }
        let next = w.pack + 1;
        let file = OpenOptions::new().write(true).create_new(true).open(self.pack_path(next))?;
        lock(&self.inner.packs).insert(next, Pack { live: 0, sealed: false, len: 0, file: None });
        w.pack = next;
        w.out = Some(BufWriter::with_capacity(1 << 20, file));
        w.len = 0;
        w.flushed = 0;
        self.inner.writing_pack.store(next, Ordering::SeqCst);
        Ok(())
    }

    /// Mark `pack` as no longer written; delete it now if nothing in it is live.
    fn seal(&self, pack: u32) {
        let dead = {
            let mut packs = lock(&self.inner.packs);
            match packs.get_mut(&pack) {
                Some(p) if p.live == 0 => packs.remove(&pack),
                Some(p) => {
                    p.sealed = true;
                    None
                }
                None => None,
            }
        };
        if let Some(p) = dead {
            drop(p.file);
            self.delete_pack(pack);
        }
    }

    fn delete_pack(&self, pack: u32) {
        // A kept store acts as a run that ended abruptly: it deletes nothing.
        if self.inner.frozen.load(Ordering::SeqCst) || self.inner.keep.load(Ordering::Relaxed) {
            return;
        }
        if let Err(e) = std::fs::remove_file(self.pack_path(pack)) {
            log::warn!("could not delete {}: {e}", self.pack_path(pack).display());
        }
    }

    /// A block's handle dropped.
    pub(super) fn release(&self, block: &BlockRef) {
        let inner = &self.inner;
        inner.live_bytes.fetch_sub(block.disk_bytes(), Ordering::Relaxed);
        lock(&inner.cache).remove(CacheKey { store: inner.store_id, block: block.id });
        let dead = {
            let mut packs = lock(&inner.packs);
            match packs.get_mut(&block.pack) {
                Some(p) => {
                    p.live = p.live.saturating_sub(1);
                    if p.live == 0 && p.sealed { packs.remove(&block.pack) } else { None }
                }
                None => None,
            }
        };
        if let Some(p) = dead {
            drop(p.file);
            self.delete_pack(block.pack);
        }
    }

    /// Copy `out.len()` samples of `block`, starting `offset` frames in, into `out`.
    pub fn read(&self, block: &BlockRef, offset: u32, out: &mut [f32]) -> io::Result<()> {
        let start = offset as usize;
        let end = start.checked_add(out.len()).filter(|e| *e <= block.frames as usize).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, format!("{} frames at {offset} run past a block of {}", out.len(), block.frames))
        })?;
        if block.is_zero() {
            out.fill(0.0);
            return Ok(());
        }
        let samples = self.samples(block)?;
        let src = samples.get(start..end).ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "block shorter than its handle says"))?;
        out.copy_from_slice(src);
        Ok(())
    }

    /// The whole block, from the cache or from disk.
    fn samples(&self, block: &BlockRef) -> io::Result<Samples> {
        let inner = &self.inner;
        let key = CacheKey { store: inner.store_id, block: block.id };
        if let Some(s) = lock(&inner.cache).get(key) {
            return Ok(s);
        }
        let end = block.byte_offset + block.disk_bytes();
        // A block still in the writer's buffer: push the buffer to the OS first.
        if block.pack == inner.writing_pack.load(Ordering::SeqCst) {
            let mut w = lock(&inner.writer);
            if w.pack == block.pack && w.flushed < end {
                if let Some(out) = w.out.as_mut() {
                    out.flush()?;
                }
                w.flushed = w.len;
            }
        }
        let file = self.pack_file(block.pack)?;
        // A buffer an evicted block left behind, when there is one: no allocation, no zeroing.
        let mut samples = lock(&inner.cache).spare.pop().unwrap_or_default();
        samples.resize(block.frames as usize, 0.0);
        match block.encoding {
            Encoding::F32 => {
                read_exact_at(&file, bytemuck::cast_slice_mut(&mut samples), block.byte_offset)?;
                #[cfg(target_endian = "big")]
                for x in samples.iter_mut() {
                    *x = f32::from_bits(u32::from_le(x.to_bits()));
                }
            }
            encoding => {
                // Integers: read the bytes into a reused byte buffer, then convert into the f32 one.
                let mut raw = lock(&inner.cache).spare_bytes.pop().unwrap_or_default();
                raw.resize(block.disk_bytes() as usize, 0);
                let read = read_exact_at(&file, &mut raw, block.byte_offset);
                if read.is_ok() {
                    decode_ints(encoding, &raw, &mut samples);
                }
                {
                    let mut cache = lock(&inner.cache);
                    if cache.spare_bytes.len() < SPARE_BUFFERS {
                        cache.spare_bytes.push(raw);
                    }
                }
                read?;
            }
        }
        let samples = Arc::new(samples);
        lock(&inner.cache).insert(key, samples.clone());
        Ok(samples)
    }

    fn pack_file(&self, pack: u32) -> io::Result<Arc<File>> {
        let mut packs = lock(&self.inner.packs);
        let p = packs.get_mut(&pack).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("pack {pack} is gone")))?;
        if let Some(f) = &p.file {
            return Ok(f.clone());
        }
        let f = Arc::new(File::open(self.pack_path(pack))?);
        p.file = Some(f.clone());
        Ok(f)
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
}
