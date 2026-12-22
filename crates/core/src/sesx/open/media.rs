//! Media file resolution, decoding, resampling, and offline source tracking for `.sesx` sessions.

mod locate;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use soundcraft_model::time::SampleRate;
use soundcraft_model::{ChannelFormat, Session, Source, SourceAudio, SourceId};

use crate::multitrack::MediaBudget;
use crate::sesx::convert::file_format_for_path;
use crate::sesx::xml_read::{RawClip, RawFile, RawTrack};
use locate::{compute_max_clip_src_ends, locate_sesx_media};

/// Loads each audio file a clip needs, resampled to the session sample rate, within the media budget.
pub(super) struct MediaLoader<'a> {
    sesx_dir: &'a Path,
    rate: SampleRate,
    file_map: HashMap<&'a str, &'a RawFile>,
    max_clip_src_end: HashMap<&'a str, u64>,
    budget: MediaBudget,
    source_cache: HashMap<(String, ChannelFormat), SourceId>,
    reported_offline: HashSet<String>,
    messages: Vec<String>,
}

impl<'a> MediaLoader<'a> {
    /// Construct a new `MediaLoader` for the given `.sesx` directory, sample rate, files, and tracks.
    pub(super) fn new(sesx_dir: &'a Path, rate: SampleRate, files: &'a [RawFile], tracks: &'a [RawTrack], limit: u64) -> Self {
        let file_map = files.iter().map(|f| (f.id.as_str(), f)).collect();
        let max_clip_src_end = compute_max_clip_src_ends(tracks);
        Self {
            sesx_dir,
            rate,
            file_map,
            max_clip_src_end,
            budget: MediaBudget::new(limit),
            source_cache: HashMap::new(),
            reported_offline: HashSet::new(),
            messages: Vec::new(),
        }
    }

    /// Resolve, decode, channel-fit, and register a clip's audio source in `session`.
    pub(super) fn resolve_source(&mut self, session: &mut Session, cl: &RawClip, format: ChannelFormat) -> Option<SourceId> {
        let key = (cl.file_id.clone(), format);
        if let Some(&existing) = self.source_cache.get(&key) {
            return Some(existing);
        }

        let resolved_buf = match self.file_map.get(cl.file_id.as_str()).copied() {
            Some(rf) => locate_sesx_media(self.sesx_dir, rf),
            None => self.sesx_dir.join(format!("missing_{}.wav", cl.file_id)),
        };
        // Decoded once per file and track format, and moved into the session, so the media is
        // held once and the budget counts all of it.
        let loaded = if resolved_buf.is_file() {
            self.budget.read(&resolved_buf, self.rate.hz(), Some(format)).map_err(|e| e.0)
        } else {
            Err("file not found".to_string())
        };
        let src_name = resolved_buf
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(if cl.name.is_empty() { "clip" } else { cl.name.as_str() })
            .to_string();
        let sid = SourceId(session.alloc());

        let offline_reason = match loaded {
            Ok(fitted) => {
                self.budget.keep(&fitted);
                let frames = fitted.frames() as u64;
                let channels = u16::try_from(fitted.num_channels()).unwrap_or(2);
                session.sources.push(Source {
                    id: sid,
                    name: src_name.clone(),
                    path: resolved_buf.to_string_lossy().into_owned(),
                    channels,
                    frames,
                    sample_rate: self.rate.hz(),
                    format: file_format_for_path(&resolved_buf),
                    time_reference: 0,
                    unsaved: false,
                });
                session.pool.insert(sid, Arc::new(SourceAudio::new(fitted)));
                None
            }
            Err(reason) => Some(reason),
        };

        if let Some(reason) = offline_reason {
            let est = self.max_clip_src_end.get(cl.file_id.as_str()).copied().unwrap_or(self.rate.hz() as u64);
            session.sources.push(Source {
                id: sid,
                name: src_name.clone(),
                path: resolved_buf.to_string_lossy().into_owned(),
                channels: format.channels() as u16,
                frames: est,
                sample_rate: self.rate.hz(),
                format: file_format_for_path(&resolved_buf),
                time_reference: 0,
                unsaved: false,
            });
            if self.reported_offline.insert(cl.file_id.clone()) {
                self.messages.push(format!("\"{src_name}\" is offline: {} ({reason})", resolved_buf.display()));
            }
        }
        self.source_cache.insert(key, sid);
        Some(sid)
    }

    /// Consume the loader and return any accumulated offline media warning messages.
    pub(super) fn into_messages(self) -> Vec<String> {
        self.messages
    }
}
