use std::io;
use std::sync::Arc;

use soundcraft_audio_io::SampleFormat;

use crate::doc::{Channel, DocError, DocState, Piece, SourceFormat};
use crate::store::{BLOCK_FRAMES, Store};

/// Audio copied out of a document: pieces per channel (sharing the document's blocks, no sample
/// copy) and the sample rate.
#[derive(Debug, Clone)]
pub struct Clip {
    pub(in crate::doc::edit) store: Store,
    pub(in crate::doc::edit) channels: Vec<Arc<Channel>>,
    pub(in crate::doc::edit) sample_rate: u32,
    /// The sample type of the document it was copied from (a new document made from the clip
    /// saves in it).
    pub(in crate::doc::edit) sample_format: SampleFormat,
}

impl Clip {
    pub fn sample_format(&self) -> SampleFormat {
        self.sample_format
    }

    pub fn store(&self) -> &Store {
        &self.store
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

    pub fn len_frames(&self) -> u64 {
        self.channels.first().map_or(0, |c| c.len())
    }

    /// A clip of new audio (one `Vec` per channel, all one length), written into `store` in
    /// blocks (f127: length-changing processes build their result this way).
    pub fn from_samples(store: &Store, sample_rate: u32, samples: &[Vec<f32>]) -> io::Result<Clip> {
        let mut channels = Vec::with_capacity(samples.len());
        for s in samples {
            let mut ch = Channel::new();
            for part in s.chunks(BLOCK_FRAMES) {
                if let Some(p) = Piece::whole(store.append(part)?) {
                    ch.push_merged(p);
                }
            }
            channels.push(Arc::new(ch));
        }
        Ok(Clip { store: store.clone(), channels, sample_rate, sample_format: SampleFormat::Float32 })
    }

    /// The clip as a document state sharing its blocks (no sample copy), for writing it out.
    pub fn to_doc(&self) -> Result<DocState, DocError> {
        let source = Arc::new(SourceFormat::synthetic(self.sample_rate, self.channels.len() as u16));
        DocState::from_shared(self.store.clone(), self.channels.clone(), self.sample_rate, source)
    }

    /// All of `doc` as a clip (shares its blocks; no sample copy).
    pub fn of_document(doc: &DocState) -> Clip {
        Clip {
            store: doc.store().clone(),
            channels: doc.channels().to_vec(),
            sample_rate: doc.sample_rate(),
            sample_format: doc.source().sample_format,
        }
    }

    /// Copy frames of channel `ch` from `start` into `out`, as [`DocState::read`].
    pub fn read(&self, ch: usize, start: u64, out: &mut [f32]) -> io::Result<usize> {
        let channel = self.channels.get(ch).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, format!("no channel {ch}")))?;
        channel.read(&self.store, start, out)
    }
}
