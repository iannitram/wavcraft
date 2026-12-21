//! ANSI visual keyboard layout and key cap definitions.

/// One key on the drawn keyboard: its name in the shortcut table (`None` for a key a chord can't
/// use, drawn blank), its label and its width in key units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyCap {
    pub name: Option<&'static str>,
    pub label: &'static str,
    pub width: f32,
}

/// Construct a unit-width bindable key cap.
const fn k(name: &'static str, label: &'static str) -> KeyCap {
    KeyCap { name: Some(name), label, width: 1.0 }
}

/// Construct a custom-width bindable key cap.
const fn kw(name: &'static str, label: &'static str, width: f32) -> KeyCap {
    KeyCap { name: Some(name), label, width }
}

/// Construct a non-bindable (blank) key cap or spacer.
const fn blank(label: &'static str, width: f32) -> KeyCap {
    KeyCap { name: None, label, width }
}

/// The ANSI layout, row by row, then a row of navigation and arrow keys.
pub const ANSI_ROWS: &[&[KeyCap]] = &[
    &[
        k("Escape", "Esc"),
        blank("", 1.0),
        k("F1", "F1"),
        k("F2", "F2"),
        k("F3", "F3"),
        k("F4", "F4"),
        blank("", 0.5),
        k("F5", "F5"),
        k("F6", "F6"),
        k("F7", "F7"),
        k("F8", "F8"),
        blank("", 0.5),
        k("F9", "F9"),
        k("F10", "F10"),
        k("F11", "F11"),
        k("F12", "F12"),
    ],
    &[
        k("Backtick", "`"),
        k("1", "1"),
        k("2", "2"),
        k("3", "3"),
        k("4", "4"),
        k("5", "5"),
        k("6", "6"),
        k("7", "7"),
        k("8", "8"),
        k("9", "9"),
        k("0", "0"),
        k("Minus", "-"),
        k("Equals", "="),
        kw("Backspace", "Bksp", 2.0),
    ],
    &[
        kw("Tab", "Tab", 1.5),
        k("Q", "Q"),
        k("W", "W"),
        k("E", "E"),
        k("R", "R"),
        k("T", "T"),
        k("Y", "Y"),
        k("U", "U"),
        k("I", "I"),
        k("O", "O"),
        k("P", "P"),
        k("OpenBracket", "["),
        k("CloseBracket", "]"),
        kw("Backslash", "\\", 1.5),
    ],
    &[
        blank("Caps", 1.75),
        k("A", "A"),
        k("S", "S"),
        k("D", "D"),
        k("F", "F"),
        k("G", "G"),
        k("H", "H"),
        k("J", "J"),
        k("K", "K"),
        k("L", "L"),
        k("Semicolon", ";"),
        blank("'", 1.0),
        kw("Enter", "Enter", 2.25),
    ],
    &[
        blank("Shift", 2.25),
        k("Z", "Z"),
        k("X", "X"),
        k("C", "C"),
        k("V", "V"),
        k("B", "B"),
        k("N", "N"),
        k("M", "M"),
        k("Comma", ","),
        k("Period", "."),
        k("Slash", "/"),
        blank("Shift", 2.75),
    ],
    &[blank("Ctrl", 1.5), blank("Alt", 1.5), blank("", 1.5), kw("Space", "Space", 6.25)],
    &[
        k("Delete", "Del"),
        k("Home", "Home"),
        k("End", "End"),
        k("PageUp", "PgUp"),
        k("PageDown", "PgDn"),
        blank("", 0.5),
        k("ArrowLeft", "←"),
        k("ArrowUp", "↑"),
        k("ArrowDown", "↓"),
        k("ArrowRight", "→"),
        k("Plus", "+"),
    ],
];
