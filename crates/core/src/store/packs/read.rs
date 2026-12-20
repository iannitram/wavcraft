//! Pack file reads: block cache lookup, positioned disk reads, and integer decoding.

use std::fs::File;
use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::store::cache::{CacheKey, SPARE_BUFFERS, Samples};
use crate::store::encoding::{decode_ints, read_exact_at};
use crate::store::{BlockRef, Encoding, Store, lock};

impl Store {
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
}
