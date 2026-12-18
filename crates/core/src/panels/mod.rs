//! The panel registry (roadmap A008): every panel of the window, with an id, a title and the
//! side it docks to by default, and which of them are shown.
//!
//! The window lists the registry in its Window menu; the settings file keeps the ids of the
//! panels that were hidden (so a panel added later starts shown); the control channel reports
//! and changes visibility by id.
//!
//! Docking (roadmap A002, A003, A006, A007): [`Layout`] puts every panel in a zone (left, right,
//! bottom; the editor panels, whose default is the centre, stay there), keeps the tab order in
//! each zone, the zone sizes and the panel maximised under the pointer, and turns the part worth
//! keeping (zone, order, active tab, sizes) into two lines of the settings file and back.
//! Closing a panel is hiding it in [`PanelSet`]. Named workspaces keep the layout as text.
//!
//! Floating panels (roadmap A004): a panel can leave its zone and float in a window of its own,
//! with a position and size ([`Float`]); the layout keeps those, writes them as a `float:` part
//! of the tab text (so settings files and workspaces carry them with no new key), and docking the
//! panel back puts it in a zone again.

mod layout;
mod metadata;
mod registry;
#[cfg(test)]
mod tests;

pub use layout::{EDITOR_MIN, FLOAT_SIZE_RANGE, Float, Layout, ZONE_SIZE_RANGE, is_movable};
pub use metadata::{MetadataDisplay, MetadataField};
pub use registry::{
    DockSide, EDITOR, FILE_LISTING_PANELS, METADATA_ITEM, MenuItem, OUT_OF_V1, PANEL_ITEMS, PanelInfo, PanelItem, PanelSet, REGISTRY, STANDARD_ITEMS,
    ZONES, by_id, is_closable, items_for, menu,
};
