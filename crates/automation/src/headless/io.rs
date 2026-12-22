use std::path::Path;
use std::sync::atomic::AtomicBool;

use wavcraft_core::actions::Editor;
use wavcraft_core::doc::history::History;
use wavcraft_core::io::{self, OpenOptions};
use wavcraft_core::mp3_options::Mp3Options;
use wavcraft_core::save::{self, AiffKind, Container, KeptType, SaveFormat, SaveOptions};

use super::{Headless, Session};
use crate::SaveArgs;

impl Headless {
    pub(super) fn open(&mut self, path: &Path) -> Result<(), String> {
        let opts = OpenOptions { sessions_root: Some(self.sessions_root.clone()), ..OpenOptions::default() };
        let doc = io::open(path, &opts, &mut |_| {}, &AtomicBool::new(false)).map_err(|e| e.to_string())?;
        let cap = History::default_cap(&self.sessions_root);
        let mut editor = Editor::new(History::new(doc, cap));
        editor.crossfades = self.crossfades;
        self.session = Some(Session { editor, selection: 0..0, path: path.to_path_buf(), kept: None, include_meta: true });
        Ok(())
    }

    /// `SAVE`, as the window's `save_with` does it with no dialog: the format from the
    /// extension (Wave64, CAF and AU too; none is a WAV), the source's sample type (with no path, the one the file was last saved with) unless `bits=`/`float=` name one (a format that cannot
    /// hold a named type refuses; otherwise the nearest it holds), the AIFF kind for this save
    /// only, the Vorbis quality, the MP3 bit rate and mono choice (`bitrate=`, `channels=`) and
    /// the metadata switch kept for later saves. MP3 is written by `save_mp3`. With no path, the
    /// file that was opened (or last saved to), when WavCraft can write its format.
    pub(super) fn save(&mut self, to: Option<&Path>, args: &SaveArgs) -> Result<(), String> {
        // Kept before the save is tried, as the window keeps them.
        if let Some(q) = args.quality {
            self.vorbis_quality = q;
        }
        if let Some(b) = args.bitrate {
            self.mp3_bitrate = b;
        }
        if let Some(c) = args.channels {
            self.mp3_mono = c == 1;
        }
        let quality = self.vorbis_quality;
        let mp3 = Mp3Options { bitrate_kbps: self.mp3_bitrate, mono: self.mp3_mono };
        let s = self.session.as_mut().ok_or_else(|| "no file is open".to_string())?;
        if let Some(m) = args.meta {
            s.include_meta = m;
        }
        let doc = s.editor.history.current().clone();
        let path = match to {
            Some(p) => p.to_path_buf(),
            None => {
                let own = SaveFormat::from_path(&s.path).filter(|f| SaveFormat::from_file_format(doc.source().format) == Some(*f));
                if own.is_none() {
                    return Err(format!("{} is not a format WavCraft saves in place: SAVE <path>", s.path.display()));
                }
                s.path.clone()
            }
        };
        // As in the window: the extension picks the format; Wave64, CAF and AU are a container of
        // their own (`format` is WAV there and unused); a name without an extension is a WAV.
        let (path, format, container) = if let Some(f) = SaveFormat::from_path(&path) {
            (path, f, None)
        } else if let Some(c) = Container::from_path(&path).filter(|c| *c != Container::Wav) {
            (path, SaveFormat::Wav, Some(c))
        } else if path.extension().is_none() {
            (path.with_extension("wav"), SaveFormat::Wav, None)
        } else {
            return Err(format!("no save format for {}", path.display()));
        };
        let wanted = args.ty.unwrap_or_else(|| KeptType::resolve(s.kept.filter(|_| to.is_none()), doc.source(), true));
        if !format.accepts(wanted) && args.ty.is_some() {
            return Err(format!("{} cannot hold {} samples: use 16 or 24 bit", format.name(), wanted.describe()));
        }
        let ty = format.fit(wanted);
        let done = match (container, format) {
            (Some(c), _) => save::save_as(&doc, &path, c, ty, &mut |_| {}),
            (None, SaveFormat::Vorbis) => save::save_vorbis(&doc, &path, quality, &mut |_| {}),
            (None, SaveFormat::Wav) => {
                let opts = SaveOptions { include_metadata: s.include_meta, ..SaveOptions::default() };
                save::save_wav_with(&doc, &path, ty, &opts, &mut |_| {})
            }
            (None, SaveFormat::Mp3) => save::save_mp3(&doc, &path, mp3, &mut |_| {}),
            (None, SaveFormat::Aiff | SaveFormat::Flac) => {
                let opts = SaveOptions { include_metadata: s.include_meta, ..SaveOptions::default() };
                save::save_format_with(&doc, &path, format, ty, args.aiff.unwrap_or(AiffKind::Aiff), &opts, &mut |_| {})
            }
        };
        done.map_err(|e| e.to_string())?;
        // An MP3 or Ogg Vorbis file has no sample type to keep.
        s.kept = format.has_sample_type().then(|| KeptType::new(ty, doc.source(), None));
        s.path = path;
        Ok(())
    }
}
