use soundcraft_model::{MAX_NAME_CHARS, Track, TrackId};

use super::super::{MtError, err};

/// Returns `"<base> <side>"` with `base` truncated so the result stays within `MAX_NAME_CHARS` characters.
/// `side` is `'L'` or `'R'`.
pub fn split_name(base: &str, side: char) -> String {
    let cut = base.chars().take(MAX_NAME_CHARS - 2).collect::<String>();
    format!("{cut} {side}")
}

/// Checks case-insensitively that no track other than `old_id` already uses `left_name` or `right_name`.
pub(super) fn check_name_conflicts(tracks: &[Track], old_id: TrackId, left_name: &str, right_name: &str) -> Result<(), MtError> {
    for t in tracks {
        if t.id != old_id {
            if t.name.eq_ignore_ascii_case(left_name) {
                return err(format!("there is already a track named {left_name:?}"));
            }
            if t.name.eq_ignore_ascii_case(right_name) {
                return err(format!("there is already a track named {right_name:?}"));
            }
        }
    }
    Ok(())
}
