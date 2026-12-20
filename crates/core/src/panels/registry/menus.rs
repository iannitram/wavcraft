//! Per-panel header menu items and menu construction.

use super::catalog::by_id;

/// One entry of a panel's menu (the ≡ button in its header).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuItem {
    /// Stable id: used by `PANELMENU <panel> run <id>`. Lower case, underscores.
    pub id: &'static str,
    pub label: &'static str,
}

/// A menu item one panel registers for itself (A048). Additive: adding a panel's items does not
/// touch its `PanelInfo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelItem {
    pub panel: &'static str,
    pub item: MenuItem,
}

/// The items every panel's menu starts with.
pub const STANDARD_ITEMS: &[MenuItem] = &[MenuItem { id: "close", label: "Close Panel" }, MenuItem { id: "maximize", label: "Maximize" }];

/// The id of the Metadata Display item, added to the menu of every panel that lists files.
pub const METADATA_ITEM: MenuItem = MenuItem { id: "metadata_display", label: "Metadata Display…" };

/// Items panels register for themselves, after the standard ones.
pub const PANEL_ITEMS: &[PanelItem] = &[PanelItem { panel: "history", item: MenuItem { id: "clear_history", label: "Clear History…" } }];

/// Panels that list files: their menu also gets the Metadata Display item. A panel that lists
/// files adds its id here (none of today's panels do).
pub const FILE_LISTING_PANELS: &[&str] = &[];

/// The menu of `panel`: the standard items, the panel's own, then Metadata Display if it lists
/// files. Empty for an id that is not registered. (`own` and `file_panels` are parameters so
/// the registration can be tested; `menu` passes the real tables.)
pub fn items_for(panel: &str, own: &[PanelItem], file_panels: &[&str]) -> Vec<MenuItem> {
    if by_id(panel).is_none() {
        return Vec::new();
    }
    let mut items: Vec<MenuItem> = STANDARD_ITEMS.to_vec();
    items.extend(own.iter().filter(|p| p.panel == panel).map(|p| p.item));
    if file_panels.contains(&panel) {
        items.push(METADATA_ITEM);
    }
    items
}

/// The menu of `panel` as the window shows it: `items_for` over the real tables, with Maximize
/// reading Restore while `maximized` says the panel is the maximised one (`Layout::maximized`).
pub fn menu(panel: &str, maximized: bool) -> Vec<MenuItem> {
    items_for(panel, PANEL_ITEMS, FILE_LISTING_PANELS)
        .into_iter()
        .map(|i| if maximized && i.id == "maximize" { MenuItem { id: "maximize", label: "Restore" } } else { i })
        .collect()
}
