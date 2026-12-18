use std::io;
use std::path::{Path, PathBuf};

use super::chord::Shortcut;
use super::command::Command;
use super::keymap::Keymap;

/// The user's key file: what differs from the default table. Text, one `command = chord` per
/// line (`#` starts a comment); a command with two chords has two lines, and `command = none`
/// means it has no chord.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overrides {
    pub entries: Vec<(Command, Vec<Shortcut>)>,
}

impl Overrides {
    /// The file's text.
    pub fn to_text(&self) -> String {
        let mut s = String::from(
            "# WavCraft keyboard shortcuts: only the keys that differ from the defaults.\n# One `command = chord` per line; `command = none` removes a command's keys.\n",
        );
        for (command, chords) in &self.entries {
            if chords.is_empty() {
                s.push_str(&format!("{} = none\n", command.name()));
            }
            for chord in chords {
                s.push_str(&format!("{} = {}\n", command.name(), chord.to_ascii()));
            }
        }
        s
    }

    /// Read the file's text. Any line that is not understood fails the whole file: a half-read
    /// key file would leave keys the user did not choose.
    pub fn parse(text: &str) -> Result<Overrides, String> {
        let mut entries: Vec<(Command, Vec<Shortcut>)> = Vec::new();
        let mut none_seen: Vec<Command> = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |why: String| format!("line {}: {why}", n + 1);
            let (name, value) = line.split_once('=').ok_or_else(|| at(format!("{line:?} is not `command = chord`")))?;
            let command = Command::from_name(name.trim()).ok_or_else(|| at(format!("no command named {:?}", name.trim())))?;
            let index = match entries.iter().position(|(c, _)| *c == command) {
                Some(i) => i,
                None => {
                    entries.push((command, Vec::new()));
                    entries.len() - 1
                }
            };
            if value.trim().eq_ignore_ascii_case("none") {
                if !entries[index].1.is_empty() || none_seen.contains(&command) {
                    return Err(at(format!("{} is given both `none` and a chord", command.name())));
                }
                none_seen.push(command);
            } else {
                if none_seen.contains(&command) {
                    return Err(at(format!("{} is given both `none` and a chord", command.name())));
                }
                entries[index].1.push(Shortcut::parse(value).map_err(at)?);
            }
        }
        Ok(Overrides { entries })
    }
}

/// The key file: `shortcuts.txt` next to the settings file, in the config folder.
pub fn default_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("wavcraft").join("shortcuts.txt"))
}

/// Maximum size of a shortcut override file read into memory: 4 MiB.
pub const MAX_SHORTCUTS_FILE_BYTES: u64 = 4 << 20;

/// The keymap the key file at `path` makes. A missing file is the defaults. A file larger than
/// [`MAX_SHORTCUTS_FILE_BYTES`], or one that can't be read or understood, is ignored (the defaults)
/// and the second value says why, to be logged: a broken key file never stops the app starting.
pub fn load(path: &Path) -> (Keymap, Option<String>) {
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (Keymap::new(), None),
        Err(e) => return (Keymap::new(), Some(format!("could not read the shortcut file {}: {e}: ignored, using the default keys", path.display()))),
    };
    if meta.len() > MAX_SHORTCUTS_FILE_BYTES {
        return (
            Keymap::new(),
            Some(format!(
                "the shortcut file {} is too large ({} bytes, limit {MAX_SHORTCUTS_FILE_BYTES}): ignored, using the default keys",
                path.display(),
                meta.len()
            )),
        );
    }
    let text = match std::fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(t) => t,
            Err(_) => return (Keymap::new(), Some(format!("the shortcut file {} is not text: ignored, using the default keys", path.display()))),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (Keymap::new(), None),
        Err(e) => return (Keymap::new(), Some(format!("could not read the shortcut file {}: {e}: ignored, using the default keys", path.display()))),
    };
    match Overrides::parse(&text).and_then(|o| Keymap::from_overrides(&o)) {
        Ok(map) => (map, None),
        Err(why) => (Keymap::new(), Some(format!("the shortcut file {} is ignored, using the default keys ({why})", path.display()))),
    }
}

/// Write `map`'s differences from the defaults to `path` (through a temporary file, then a
/// rename). With none, the file is removed.
pub fn save(path: &Path, map: &Keymap) -> io::Result<()> {
    let overrides = map.overrides();
    if overrides.entries.is_empty() {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("txt.tmp");
    std::fs::write(&tmp, overrides.to_text())?;
    std::fs::rename(&tmp, path)
}
