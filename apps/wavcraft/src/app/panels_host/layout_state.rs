//! Panel visibility, floating window reconciliation, snapshots, and workspace reports.

use crate::app::*;

impl WaveApp {
    /// Show or hide a registered panel and keep the choice in the settings file.
    pub(in crate::app) fn set_panel(&mut self, id: &str, shown: bool) {
        if !self.panels.set(id, shown) {
            return;
        }
        self.save_panels();
    }

    /// Keep which panels are shown and where they are docked in the settings file.
    pub(in crate::app) fn save_panels(&mut self) {
        if let Some(m) = &self.monitors {
            self.layout.tag_monitors(m);
        }
        self.settings.hidden_panels = self.panels.hidden_ids();
        (self.settings.panel_layout, self.settings.zone_sizes) = self.layout.encode();
        self.settings.workspace = self.workspaces.current().to_string();
        self.layout_dirty = false;
        if let Some(file) = &self.settings_path
            && let Err(e) = self.settings.save(file)
        {
            log::warn!(target: "wavcraft", "could not save the panel layout to {}: {e}", file.display());
        }
    }

    /// Move floating windows whose monitor is gone onto the primary one and keep every window
    /// inside its monitor (only when the monitors are known: see `monitors`). True when any moved.
    pub(in crate::app) fn reconcile_floats(&mut self) -> bool {
        let Some(m) = &self.monitors else { return false };
        let n = self.layout.reconcile_monitors(m);
        if n > 0 {
            log::info!(target: "wavcraft", "{n} floating window(s) moved onto a monitor that is there");
        }
        n > 0
    }

    /// The answer to `MONITORS` and `MONITORS simulate|real`.
    pub(in crate::app) fn monitors_report(&self) -> String {
        match &self.monitors {
            None => "OK monitors=real".to_string(),
            Some(m) => {
                let list: Vec<String> = m.iter().map(|m| format!("{}@{},{},{},{}", m.name, m.pos[0], m.pos[1], m.size[0], m.size[1])).collect();
                format!("OK monitors=simulated:{}", list.join("|"))
            }
        }
    }

    /// The layout as a workspace would keep it.
    pub(in crate::app) fn snapshot(&self) -> Snapshot {
        Snapshot::capture(&self.panels, &self.layout)
    }

    /// Put a workspace's panels and layout on screen and keep them in the settings file.
    pub(in crate::app) fn apply_snapshot(&mut self, snap: &Snapshot) {
        (self.panels, self.layout) = snap.restore();
        self.reconcile_floats();
        self.save_panels();
    }

    /// `WORKSPACE save|switch|reset|delete <name>` (also the Window › Workspace menu). Returns
    /// the reason it was refused.
    pub(in crate::app) fn workspace_command(&mut self, text: &str) -> Result<(), String> {
        let (verb, name) = text.trim().split_once(char::is_whitespace).map_or((text.trim(), ""), |(v, n)| (v, n.trim()));
        match verb {
            "save" => {
                let snap = self.snapshot();
                self.workspaces.save(name, &snap)?;
                self.save_panels();
            }
            "switch" => {
                let snap = self.workspaces.switch(name)?;
                self.apply_snapshot(&snap);
            }
            "reset" => {
                let snap = self.workspaces.reset(Some(name))?;
                self.apply_snapshot(&snap);
            }
            "delete" => self.workspaces.delete(name)?,
            _ => return Err("WORKSPACE save <name> | switch <name> | reset [name] | delete <name>".into()),
        }
        Ok(())
    }

    /// The answer to `WORKSPACES` and `WORKSPACE …`.
    pub(in crate::app) fn workspaces_report(&self) -> String {
        format!("OK {}", self.workspaces.report(&self.snapshot()))
    }

    /// Close a panel (hide it in the registry; the Window menu brings it back).
    pub(in crate::app) fn close_panel(&mut self, id: &str) {
        self.layout.apply_command(&mut self.panels, &format!("close {id}")).ok();
        self.save_panels();
    }

    /// The answer to `PANELS` and `PANEL …`: which panels are shown, then the zones.
    pub(in crate::app) fn panels_report(&self) -> String {
        let kind = self.float_kind.map_or(String::new(), |k| format!(" float_window={k}"));
        // The Podcast face has no dock zones or floating panels: report the zones of a set with every
        // movable panel hidden. The user's own set and layout stay as they are.
        let mut docked = self.panels.clone();
        let mut kind = kind;
        if self.face == settings::Face::Podcast {
            for p in panels::REGISTRY.iter().filter(|p| panels::is_movable(p.id)) {
                docked.set(p.id, false);
            }
            kind.clear();
        }
        format!("OK {} levels={} {}{kind}", self.panels.report(), u8::from(self.meters.show_levels), self.layout.report(&docked))
    }
}
