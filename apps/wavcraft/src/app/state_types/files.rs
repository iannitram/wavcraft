//! Files panel metadata types, path helpers, and spectrogram texture cache.

use crate::app::*;

/// A file added by File › Import (f63): listed in the Files panel, but not open. Only its header
/// was read (`info`); it gets a session store when it is first made current.
pub(in crate::app) struct Import {
    pub(in crate::app) path: PathBuf,
    pub(in crate::app) info: FileInfo,
}

/// What the Files panel shows about an open document's file beyond its audio, from its header.
#[derive(Default, Clone)]
pub(in crate::app) struct Meta {
    pub(in crate::app) title: String,
    pub(in crate::app) size: u64,
}

/// Whether two paths are the same file (equal, or the same after resolving links).
pub(in crate::app) fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

/// The Files panel's Bits text for a sample type.
pub(in crate::app) fn bits_text(f: SampleFormat) -> &'static str {
    match f {
        SampleFormat::Int8 => "8",
        SampleFormat::Int16 => "16",
        SampleFormat::Int24 => "24",
        SampleFormat::Int32 => "32",
        SampleFormat::Float32 => "32f",
        SampleFormat::Float64 => "64f",
        SampleFormat::Compressed => "-",
    }
}

/// Platform-specific label for revealing a file in the system file browser.
pub(in crate::app) fn reveal_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "Reveal in Finder"
    } else if cfg!(target_os = "windows") {
        "Reveal in Explorer"
    } else {
        "Show in Folder"
    }
}

/// Display file name for a path, falling back to `Untitled`.
pub(in crate::app) fn path_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(|| "Untitled".to_string(), |n| n.to_string_lossy().into_owned())
}

/// The window title: the open file's name (with `*` while it has unsaved changes), or "WavCraft"
/// when no file is open.
pub(in crate::app) fn window_title(name: &str, unsaved: bool, open: bool) -> String {
    if !open {
        return "WavCraft".to_string();
    }
    let star = if unsaved { "*" } else { "" };
    format!("{star}{name} — WavCraft")
}

/// The newest spectrogram picture, one texture per channel, kept until the next one arrives.
pub(in crate::app) struct SpectrumCache {
    pub(in crate::app) job: Job,
    pub(in crate::app) textures: Vec<TextureHandle>,
}
