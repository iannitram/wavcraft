//! Single-channel piece table ([`Channel`]) mapping timeline frame positions to store [`Piece`]s.

use std::io;
use std::sync::Arc;

use crate::store::Store;

mod piece;
pub use piece::Piece;

/// One channel: pieces in order, and `ends[i]` = frames up to and including piece `i`.
#[derive(Debug, Clone, Default)]
pub struct Channel {
    pieces: Vec<Piece>,
    ends: Vec<u64>,
}

impl Channel {
    /// Construct an empty channel with zero frames.
    pub fn new() -> Channel {
        Channel::default()
    }

    /// Construct a channel by appending each piece in order.
    pub fn from_pieces(pieces: impl IntoIterator<Item = Piece>) -> Channel {
        let mut ch = Channel::new();
        for p in pieces {
            ch.push(p);
        }
        ch
    }

    /// Add a piece at the end.
    pub fn push(&mut self, piece: Piece) {
        if piece.len == 0 {
            return;
        }
        self.ends.push(self.len() + u64::from(piece.len));
        self.pieces.push(piece);
    }

    /// Add a piece at the end, joining it to the last piece when it continues that piece in the
    /// same block (so cutting and pasting back does not leave the piece list longer).
    pub fn push_merged(&mut self, piece: Piece) {
        if let (Some(last), Some(end)) = (self.pieces.last_mut(), self.ends.last_mut())
            && Arc::ptr_eq(&last.block, &piece.block)
            && u64::from(last.offset) + u64::from(last.len) == u64::from(piece.offset)
            && let Some(len) = last.len.checked_add(piece.len)
        {
            last.len = len;
            *end += u64::from(piece.len);
            return;
        }
        self.push(piece);
    }

    /// Add `frames` of silence at the end (zero-block pieces of at most `u32::MAX` frames).
    pub fn push_zeros(&mut self, mut frames: u64) {
        while frames > 0 {
            let n = frames.min(u64::from(u32::MAX)) as u32;
            if let Some(p) = Piece::zeros(n) {
                self.push(p);
            }
            frames -= u64::from(n);
        }
    }

    /// Length in frames.
    pub fn len(&self) -> u64 {
        self.ends.last().copied().unwrap_or(0)
    }

    /// Whether the channel contains zero frames.
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// Ordered slice of pieces comprising this channel.
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// Number of pieces in this channel.
    pub fn piece_count(&self) -> usize {
        self.pieces.len()
    }

    /// The frame where piece `i` starts (the length, for `i == piece_count()`; `None` past that).
    pub fn piece_start(&self, i: usize) -> Option<u64> {
        if i == 0 { Some(0) } else { self.ends.get(i - 1).copied() }
    }

    /// Which piece holds `frame`, and how far into that piece it is. `None` when `frame` is at
    /// or past the end (`frame >= len()`): no piece holds it.
    pub fn locate(&self, frame: u64) -> Option<(usize, u32)> {
        let i = self.ends.partition_point(|&end| end <= frame);
        let start = self.piece_start(i)?;
        self.pieces.get(i)?;
        Some((i, (frame - start) as u32))
    }

    /// Make a piece start exactly at `frame`, splitting the piece that holds it in two if
    /// needed, and return that piece's index. `frame == len()` returns `piece_count()` (where a
    /// piece added at the end would go). `None` past the end. Never touches samples.
    pub fn split_at(&mut self, frame: u64) -> Option<usize> {
        if frame == self.len() {
            return Some(self.pieces.len());
        }
        let (i, off) = self.locate(frame)?;
        if off == 0 {
            return Some(i);
        }
        let piece = self.pieces.get(i)?;
        let (left, right) = (piece.sub(0, off)?, piece.sub(off, piece.len)?);
        if let Some(slot) = self.pieces.get_mut(i) {
            *slot = left;
        }
        self.pieces.insert(i + 1, right);
        self.ends.insert(i, frame);
        Some(i + 1)
    }

    /// Copy frames from `start` into `out` through the store's cache. Returns how many were
    /// read: `out.len()`, or fewer when the channel ends first (0 at or past the end).
    pub fn read(&self, store: &Store, start: u64, out: &mut [f32]) -> io::Result<usize> {
        let Some((mut i, mut off)) = self.locate(start) else { return Ok(0) };
        let want = (self.len() - start).min(out.len() as u64) as usize;
        let mut done = 0;
        while done < want {
            let Some(piece) = self.pieces.get(i) else { break };
            let n = ((piece.len - off) as usize).min(want - done);
            let dst = out.get_mut(done..done + n).ok_or_else(|| io::Error::other("read buffer"))?;
            store.read(piece.block.block(), piece.offset + off, dst)?;
            done += n;
            i += 1;
            off = 0;
        }
        Ok(done)
    }
}
