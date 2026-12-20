//! Translatable interface text (roadmap A289): a small message catalogue, key -> text.
//!
//! English (`i18n/en.txt`) is the source: every key the code uses must be in it (a test scans the
//! source for `tr("…")` calls). Other languages are further built-in files in [`LANGUAGES`];
//! a key a language lacks falls back to English and is logged once. The pseudo-locale is made
//! from the English file by [`pseudo`] (accented letters, padded, in brackets) so untranslated
//! or clipped strings show up on screen; it needs no file.
//!
//! Text with blanks to fill uses `{0}`, `{1}`, … ([`tr_args`]). The language is a setting
//! (`language = <code>` in the settings file); [`set_language`] switches it at run time.

mod catalogue;
mod state;
#[cfg(test)]
mod tests;
mod translator;

pub use catalogue::{ENGLISH, LANGUAGES, PSEUDO, fill, is_language, language_codes, parse, pseudo};
pub use state::{language, missing, set_language, tr, tr_args};
pub use translator::Translator;
