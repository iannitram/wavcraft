//! Action catalog: identifiers, metadata table, effect actions, snapping toggles, and lookups.

mod effects;
mod lookup;
mod snap;
mod table;
mod types;

pub use effects::{ONE_SHOT, all_actions};
pub(super) use lookup::repeatable;
pub use lookup::{ZOOM_PRESET_ACTIONS, action, by_name, clipboard_index, id_by_name, zoom_preset_slot};
pub use snap::{snap_flag, snap_flag_value, toggle_snap};
pub use table::TABLE;
pub use types::{Action, ActionId, Kind};
