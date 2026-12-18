//! Recording a take (roadmap C020-C023): the audio side, with no UI and no audio device.
//!
//! The path of a sample: the input callback (or the fake input's timer thread) calls
//! [`Ring::push`], which never blocks, locks or allocates and drops whole frames, counting them,
//! when the writer falls behind. A writer thread ([`Recorder`]) drains the ring and appends to the
//! take through [`TakeWriter`], which keeps the WAV header valid on disk at all times: it is
//! written (with zero data) when the file is made, and its two size fields are rewritten and the
//! file synced about once a second. A process killed mid-take leaves a plain WAV that every
//! reader opens, holding everything up to the last header update (at most about a second less
//! than was recorded; the bytes after it are still in the file for a repair tool to find).
//!
//! A take never overwrites a file ([`create_take`] makes it with exclusive create).

mod fake;
mod format;
mod recorder;
mod ring;
mod writer;

#[cfg(test)]
mod tests;

pub use fake::{ENV_FAKE_INPUT, FakeInput, FakeSpec};
pub use format::{ChannelPick, HEADER_BYTES, MAX_INPUTS, RecFormat};
pub use recorder::{HEADER_INTERVAL, RecStatus, Recorder, Take};
pub use ring::{MonitorRing, Ring};
pub use writer::{MARKER_SUFFIX, MAX_DATA_BYTES, TakeWriter, create_take, marker_path, take_stem};
