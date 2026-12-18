use std::sync::OnceLock;

use super::table::TABLE;
use super::types::{Action, ActionId, Kind, edit};
use crate::effects;

/// The one-shot effects (B002). Kept apart from [`TABLE`] (which holds no `effect.` rows; the
/// registry's effects come through [`all_actions`]) and listed by [`all_actions`] before the registry's.
/// They run synchronously on the caller's thread (the UI thread in the app), so a long
/// selection freezes the window until the effect finishes.
pub const ONE_SHOT: &[Action] = &[
    // One-shot effects on the selection (the whole file with none). Amplify uses the editor's
    // `params` (control verb `PARAM`). Amplify has no row: the registry's Amplify (E2, #28) owns
    // `effect.amplify`, and `ActionId::Amplify` still runs through `Editor::run` with `amplify.db`.
    // Normalize has no row: the registry's Normalize (E3, #29) owns `effect.normalize`, and
    // `ActionId::Normalize` still runs through `Editor::run`.
    edit(ActionId::Reverse, "effect.reverse", "Reverse"),
    edit(ActionId::FadeInLinear, "effect.fadeIn.linear", "Fade In (Linear)"),
    edit(ActionId::FadeInCosine, "effect.fadeIn.cosine", "Fade In (Raised Cosine)"),
    edit(ActionId::FadeOutLinear, "effect.fadeOut.linear", "Fade Out (Linear)"),
    edit(ActionId::FadeOutCosine, "effect.fadeOut.cosine", "Fade Out (Raised Cosine)"),
];

/// One row per registered effect (`effect.<id>`, menu text its name), built once. The names are
/// leaked once so rows can be `'static` like the table's.
fn effect_rows() -> &'static [Action] {
    static ROWS: OnceLock<Vec<Action>> = OnceLock::new();
    ROWS.get_or_init(|| {
        effects::all()
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let name = format!("effect.{}", e.id());
                // Avoid duplicate action names if a one-shot row shares a registered effect id.
                if ONE_SHOT.iter().any(|a| a.name == name) {
                    return None;
                }
                Some(Action { id: ActionId::Effect(i as u16), name: Box::leak(name.into_boxed_str()), menu: e.name(), kind: Kind::Edit })
            })
            .collect()
    })
}

/// The table's rows followed by one row per registered effect: the whole action table.
pub fn all_actions() -> impl Iterator<Item = &'static Action> {
    TABLE.iter().chain(ONE_SHOT).chain(effect_rows())
}
