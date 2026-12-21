//! Media file resolution, decoding, resampling, and offline source tracking for `.sesx` sessions.

mod locate;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use soundcraft_audio_io::AudioBuffer;
use soundcraft_model::time::SampleRate;
use soundcraft_model::{ChannelFormat, Session, Source, SourceAudio, SourceId};

use crate::multitrack::{fit_channels, read_audio_file, resample_model_buffer};
use crate::sesx::convert::file_format_for_path;
use crate::sesx::xml_read::{RawClip, RawFile, RawTrack};
use locate::{compute_max_clip_src_ends, locate_sesx_media};

/// Decodes and caches each unique audio file once, resampled to the session sample rate.
pub(super) struct MediaLoader<'a> {
    sesx_dir: &'a Path,
    rate: SampleRate,
    file_map: HashMap<&'a str, &'a RawFile>,
    max_clip_src_end: HashMap<&'a str, u64>,
    decoded_files: HashMap<String, (PathBuf, Result<AudioBuffer, String>)>,
    source_cache: HashMap<(String, ChannelFormat), SourceId>,
    reported_offline: HashSet<String>,
    messages: Vec<String>,
}

impl<'a> MediaLoader<'a> {
    /// Construct a new `MediaLoader` for the given `.sesx` directory, sample rate, files, and tracks.
    pub(super) fn new(sesx_dir: &'a Path, rate: SampleRate, files: &'a [RawFile], tracks: &'a [RawTrack]) -> Self {
        let file_map = files.iter().map(|f| (f.id.as_str(), f)).collect();
        let max_clip_src_end = compute_max_clip_src_ends(tracks);
        Self {
            sesx_dir,
            rate,
            file_map,
            max_clip_src_end,
            decoded_files: HashMap::new(),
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

        if !self.decoded_files.contains_key(&cl.file_id) {
            let raw_file = self.file_map.get(cl.file_id.as_str()).copied();
            let resolved_path = match raw_file {
                Some(rf) => locate_sesx_media(self.sesx_dir, rf),
                None => self.sesx_dir.join(format!("missing_{}.wav", cl.file_id)),
            };
            let loaded = if resolved_path.is_file() {
                read_audio_file(&resolved_path)
                    .and_then(|a| if a.sample_rate != self.rate.hz() { resample_model_buffer(a, self.rate.hz()) } else { Ok(a) })
                    .map_err(|e| e.0)
            } else {
                Err("file not found".to_string())
            };
            self.decoded_files.insert(cl.file_id.clone(), (resolved_path, loaded));
        }

        let (resolved, decoded) = self.decoded_files.get(&cl.file_id)?;
        let resolved_buf = resolved.clone();
        let src_name = resolved_buf
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(if cl.name.is_empty() { "clip" } else { cl.name.as_str() })
            .to_string();
        let sid = SourceId(session.alloc());

        let offline_reason = match decoded {
            Ok(buf) => match fit_channels(buf.clone(), format) {
                Ok(fitted) => {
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
                Err(e) => Some(e.0),
            },
            Err(reason) => Some(reason.clone()),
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
