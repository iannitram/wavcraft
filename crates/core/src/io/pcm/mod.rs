//! PCM conversion and chunked streaming into the session store, matching `soundcraft-audio-io`'s
//! `pcm::decode_sample`.

mod decode;
mod stream;
mod stream_i16;

pub(super) use decode::PcmKind;
#[cfg(test)]
pub(super) use decode::{decode_sample, deinterleave};
pub(super) use stream::stream_pcm;
