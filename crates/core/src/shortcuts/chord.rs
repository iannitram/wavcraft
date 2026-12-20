use std::fmt;

/// A key with its modifiers. `key` is egui's key name (`"Z"`, `"Delete"`, `"ArrowUp"`); `cmd` is
/// Command on a Mac and Ctrl elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub cmd: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: &'static str,
}

pub(super) const fn key(key: &'static str) -> Shortcut {
    Shortcut { cmd: false, shift: false, alt: false, key }
}
pub(super) const fn cmd(key: &'static str) -> Shortcut {
    Shortcut { cmd: true, shift: false, alt: false, key }
}
pub(super) const fn cmd_shift(key: &'static str) -> Shortcut {
    Shortcut { cmd: true, shift: true, alt: false, key }
}
pub(super) const fn cmd_alt(key: &'static str) -> Shortcut {
    Shortcut { cmd: true, shift: false, alt: true, key }
}
pub(super) const fn alt_shift(key: &'static str) -> Shortcut {
    Shortcut { cmd: false, shift: true, alt: true, key }
}
pub(super) const fn shift(key: &'static str) -> Shortcut {
    Shortcut { cmd: false, shift: true, alt: false, key }
}
pub(super) const fn alt(key: &'static str) -> Shortcut {
    Shortcut { cmd: false, shift: false, alt: true, key }
}

/// Every key name a chord may use (egui's `Key::name`), for parsing text into a chord.
const KEY_NAMES: &[&str] = &[
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "Space",
    "Enter",
    "Tab",
    "Escape",
    "Delete",
    "Backspace",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "Equals",
    "Minus",
    "Plus",
    "Backslash",
    "Comma",
    "Period",
    "Slash",
    "Semicolon",
    "Backtick",
    "OpenBracket",
    "CloseBracket",
];

/// Typed-out spellings of keys: the symbol, or a shorter word.
const KEY_ALIASES: &[(&str, &str)] = &[
    ("=", "Equals"),
    ("-", "Minus"),
    ("+", "Plus"),
    ("\\", "Backslash"),
    (",", "Comma"),
    (".", "Period"),
    ("/", "Slash"),
    (";", "Semicolon"),
    ("`", "Backtick"),
    ("[", "OpenBracket"),
    ("]", "CloseBracket"),
    ("up", "ArrowUp"),
    ("down", "ArrowDown"),
    ("left", "ArrowLeft"),
    ("right", "ArrowRight"),
    ("del", "Delete"),
    ("esc", "Escape"),
    ("return", "Enter"),
    ("pgup", "PageUp"),
    ("pgdn", "PageDown"),
];

impl Shortcut {
    /// How a menu shows it: `⌘⇧Z` on a Mac, `Ctrl+Shift+Z` elsewhere.
    pub fn text(&self, mac: bool) -> String {
        let key = match self.key {
            "ArrowUp" => "↑",
            "ArrowDown" => "↓",
            "Delete" if mac => "⌦",
            "Backspace" if mac => "⌫",
            "Equals" => "=",
            "Minus" => "−",
            "Backslash" => "\\",
            k => k,
        };
        if mac {
            format!("{}{}{}{key}", if self.alt { "⌥" } else { "" }, if self.shift { "⇧" } else { "" }, if self.cmd { "⌘" } else { "" })
        } else {
            let mut s = String::new();
            for (on, name) in [(self.cmd, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
                if on {
                    s.push_str(name);
                }
            }
            s + key
        }
    }

    /// A chord typed as text: modifiers and a key joined by `+`, in any order and case
    /// (`Ctrl+Shift+Z`, `cmd+z`, `shift+=`, `F3`, `Space`). `Ctrl`, `Cmd`, `Command` and `Primary`
    /// all mean the platform's command key, so a script writes one spelling for every platform.
    pub fn parse(text: &str) -> Result<Shortcut, String> {
        let text = text.trim();
        // The key is the last part; a trailing `+` is the Plus key ("Ctrl++").
        let (mods, key_text) = match text.strip_suffix('+') {
            Some(rest) if rest.is_empty() || rest.ends_with('+') => (rest.trim_end_matches('+'), "+"),
            _ => text.rsplit_once('+').unwrap_or(("", text)),
        };
        let mut chord = Shortcut { cmd: false, shift: false, alt: false, key: "" };
        for m in mods.split('+').map(str::trim).filter(|m| !m.is_empty()) {
            match m.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "cmd" | "command" | "primary" | "⌘" => chord.cmd = true,
                "shift" | "⇧" => chord.shift = true,
                "alt" | "option" | "opt" | "⌥" => chord.alt = true,
                other => return Err(format!("unknown modifier {other:?} in {text:?}")),
            }
        }
        let key_text = key_text.trim();
        let lower = key_text.to_ascii_lowercase();
        let name = KEY_ALIASES
            .iter()
            .find(|(alias, _)| *alias == lower)
            .map(|(_, name)| *name)
            .or_else(|| KEY_NAMES.iter().copied().find(|n| n.eq_ignore_ascii_case(key_text)));
        match name {
            Some(name) => Ok(Shortcut { key: name, ..chord }),
            None => Err(format!("unknown key {key_text:?} in {text:?}")),
        }
    }

    /// A chord from a key name (egui's `Key::name`) and its modifiers; `None` for a key the
    /// table has no name for.
    pub fn from_parts(cmd: bool, shift: bool, alt: bool, key_name: &str) -> Option<Shortcut> {
        KEY_NAMES.iter().copied().find(|n| *n == key_name).map(|key| Shortcut { cmd, shift, alt, key })
    }

    /// The plain-ASCII spelling the key file and the control channel use (`Ctrl+Shift+ArrowUp`):
    /// the key's own name, never a symbol, so [`Shortcut::parse`] always reads it back.
    pub fn to_ascii(&self) -> String {
        let mut s = String::new();
        for (on, name) in [(self.cmd, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
            if on {
                s.push_str(name);
            }
        }
        s + self.key
    }
}

impl fmt::Display for Shortcut {
    /// The Windows/Linux spelling, which [`Shortcut::parse`] reads back.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text(false))
    }
}
