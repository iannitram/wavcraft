//! The Video panel (f122): the picture of a video file (MOV/MP4) at the playhead or cursor.
//!
//! Decoding is `soundcraft-video` (MIT OR Apache-2.0: pure Rust H.264, ProRes and Motion JPEG,
//! ISO base media demux), on a worker thread that owns the `Movie` (positioned reads of the file,
//! never the whole file in memory, and a cache of `CACHE_FRAMES` decoded frames). The window
//! thread only sends times and receives finished pictures, so it never waits for a decode. Frames
//! are scaled down on the worker to at most `MAX_W` x `MAX_H` before they become a texture.

mod decode;
mod panel;
#[cfg(test)]
mod tests;
mod types;

pub use decode::probe;
pub use panel::{VideoPanel, Waiters};
