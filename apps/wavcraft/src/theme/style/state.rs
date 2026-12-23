#[cfg(not(test))]
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use super::super::palette::{CHARCOAL, CHARCOAL_GREEN, CLASSIC, DARK, LIGHT, Palette};

/// Which concrete palette set is active (`System` resolves to `Dark` or `Light`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ThemeSet {
    Dark = 0,
    Light = 1,
    Charcoal = 2,
    Classic = 3,
}

impl ThemeSet {
    /// Whether the surrounding chrome (`egui::Visuals` base) is dark.
    pub fn is_dark_chrome(self) -> bool {
        matches!(self, ThemeSet::Dark | ThemeSet::Charcoal)
    }

    fn from_u8(v: u8) -> ThemeSet {
        match v {
            1 => ThemeSet::Light,
            2 => ThemeSet::Charcoal,
            3 => ThemeSet::Classic,
            _ => ThemeSet::Dark,
        }
    }
}

/// Which palette set is showing. The app sets it every frame.
#[cfg(not(test))]
static ACTIVE_SET: AtomicU8 = AtomicU8::new(ThemeSet::Dark as u8);
/// Whether the UI uses green accents instead of blue.
#[cfg(not(test))]
static GREEN_ACCENT: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static ACTIVE_SET: std::cell::Cell<u8> = const { std::cell::Cell::new(ThemeSet::Dark as u8) };
    static GREEN_ACCENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Show the chosen palette set (`Dark`, `Light`, `Charcoal`, or `Classic`).
pub fn set_theme(set: ThemeSet) {
    #[cfg(not(test))]
    ACTIVE_SET.store(set as u8, Ordering::Relaxed);
    #[cfg(test)]
    ACTIVE_SET.with(|s| s.set(set as u8));
}

/// Switch the UI accent between green (`true`) and blue (`false`).
pub fn set_green_accent(green: bool) {
    #[cfg(not(test))]
    GREEN_ACCENT.store(green, Ordering::Relaxed);
    #[cfg(test)]
    GREEN_ACCENT.with(|g| g.set(green));
}

/// Whether the green UI accent is active.
pub fn green_accent() -> bool {
    #[cfg(not(test))]
    return GREEN_ACCENT.load(Ordering::Relaxed);
    #[cfg(test)]
    GREEN_ACCENT.with(std::cell::Cell::get)
}

/// Show the dark set (`true`) or the light set (`false`).
#[cfg(test)]
pub fn set_dark(dark: bool) {
    set_theme(if dark { ThemeSet::Dark } else { ThemeSet::Light });
}

/// The palette set currently active.
pub fn active_set() -> ThemeSet {
    #[cfg(not(test))]
    let v = ACTIVE_SET.load(Ordering::Relaxed);
    #[cfg(test)]
    let v = ACTIVE_SET.with(std::cell::Cell::get);
    ThemeSet::from_u8(v)
}

/// The set that is showing now. Panels call this when they paint.
pub fn pal() -> &'static Palette {
    palette_for(active_set(), green_accent())
}

/// The palette of `set`, with the green accent or the blue one.
pub(super) fn palette_for(set: ThemeSet, green: bool) -> &'static Palette {
    match set {
        ThemeSet::Dark => &DARK,
        ThemeSet::Light => &LIGHT,
        ThemeSet::Charcoal if green => &CHARCOAL_GREEN,
        ThemeSet::Charcoal => &CHARCOAL,
        ThemeSet::Classic => &CLASSIC,
    }
}
