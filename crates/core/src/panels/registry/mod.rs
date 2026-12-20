//! Panel registry, panel menus, and [`PanelSet`] visibility state.

mod catalog;
mod menus;
#[cfg(test)]
mod tests;
mod visibility;

pub use catalog::{DockSide, EDITOR, PanelInfo, REGISTRY, ZONES, by_id, is_closable};
pub use menus::{FILE_LISTING_PANELS, METADATA_ITEM, MenuItem, PANEL_ITEMS, PanelItem, STANDARD_ITEMS, items_for, menu};
pub use visibility::{OUT_OF_V1, PanelSet};
