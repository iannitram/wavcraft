//! A long folder path on one line: the middle is left out and hovering shows the whole of it
//! (design audit dialogs-24).

use std::path::Path;

use egui::{FontId, Label, Response, RichText, TextStyle, Ui};

/// The mark that stands for the part left out.
const GAP: char = '…';

/// `text` if `fits` says it does, else its start and end around [`GAP`], as long as still fits.
pub(crate) fn shortened(text: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(text) {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let cut = |keep: usize| {
        let head = keep / 3;
        let start: String = chars.iter().take(head).collect();
        let end: String = chars.iter().skip(chars.len() - (keep - head)).collect();
        format!("{start}{GAP}{end}")
    };
    // The most characters that fit, by halving.
    let (mut low, mut high) = (0, chars.len().saturating_sub(1));
    while low < high {
        let mid = (low + high).div_ceil(2);
        if fits(&cut(mid)) {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    cut(low)
}

/// `text` shortened to the dialogs' path width in the `style` font. Show the whole on hover.
fn elide_middle(ui: &Ui, style: TextStyle, text: &str) -> String {
    let font: FontId = style.resolve(ui.style());
    let width = crate::theme::metrics().dialog_path_width;
    shortened(text, |t| ui.painter().layout_no_wrap(t.to_string(), font.clone(), ui.visuals().text_color()).size().x <= width)
}

/// A folder's path on one line in the fixed font, its middle left out when long.
pub(crate) fn path_label(ui: &mut Ui, path: &Path) -> Response {
    let whole = path.display().to_string();
    let short = elide_middle(ui, TextStyle::Monospace, &whole);
    let cut = short != whole;
    let label = ui.add(Label::new(RichText::new(short).monospace()).extend());
    if cut { label.on_hover_text(whole) } else { label }
}

#[cfg(test)]
#[path = "path_tests.rs"]
mod tests;
