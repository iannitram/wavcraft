use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender};

use wavcraft_core::DocState;
use wavcraft_core::diagnostics::{Region, Tool, declick, declip};

/// What the user asked for this frame.
#[derive(Debug, PartialEq)]
pub enum Ask {
    Scan,
    Cancel,
    /// Move the cursor to this region.
    Goto(Region),
    /// Repair these rows (indices into the list).
    Repair(Vec<usize>),
}

/// A finished scan, tied to the document it read.
pub struct Scanned {
    pub(super) tool: Tool,
    pub(super) doc: Arc<DocState>,
    pub(super) regions: Vec<Region>,
    pub(super) skipped: Vec<bool>,
    pub(super) truncated: bool,
}

pub(super) struct Running {
    pub(super) rx: Receiver<Result<Scanned, String>>,
    pub(super) cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct DiagPanel {
    pub open: bool,
    /// 0 DeClipper, 1 DeClicker.
    pub(super) kind: usize,
    pub(super) declip: [f64; 2],
    pub(super) declick: [f64; 2],
    pub(super) running: Option<Running>,
    pub(super) found: Option<Scanned>,
    pub(super) selected: BTreeSet<usize>,
    /// A control-channel scan waiting for its answer.
    pub reply: Option<Sender<String>>,
    pub(super) message: String,
}

impl DiagPanel {
    /// Creates a closed `DiagPanel` seeded with default DeClipper and DeClicker parameter values.
    pub fn new() -> DiagPanel {
        let (d, c) = (declip::Params::default(), declick::Params::default());
        DiagPanel { declip: [d.threshold_db, f64::from(d.min_run)], declick: [c.sensitivity, c.max_width_ms], ..DiagPanel::default() }
    }

    /// Returns `true` while a background diagnostics scan thread is running.
    pub fn scanning(&self) -> bool {
        self.running.is_some()
    }

    /// The tool as the window's settings have it.
    pub fn tool(&self) -> Tool {
        if self.kind == 0 {
            Tool::DeClip(declip::Params { threshold_db: self.declip[0], min_run: self.declip[1] as u32 })
        } else {
            Tool::DeClick(declick::Params::from_list(&self.declick))
        }
    }

    /// Show `tool` with its settings in the window (the control channel's scan).
    pub fn set_tool(&mut self, tool: Tool) {
        match tool {
            Tool::DeClip(p) => {
                self.kind = 0;
                self.declip = [p.threshold_db, f64::from(p.min_run)];
            }
            Tool::DeClick(p) => {
                self.kind = 1;
                self.declick = [p.sensitivity, p.max_width_ms];
            }
        }
    }

    /// Returns the number of detected defect regions in the last completed scan (0 if none).
    pub fn region_count(&self) -> usize {
        self.found.as_ref().map_or(0, |s| s.regions.len())
    }

    /// The tool, document and regions for `rows`, or why they cannot be repaired now.
    pub fn plan(&self, rows: &[usize], current: &Arc<DocState>) -> Result<(Tool, Arc<DocState>, Vec<Region>), String> {
        let Some(s) = &self.found else { return Err("scan first".to_string()) };
        // Pointer equality verifies the scan belongs to the exact current DocState; any edit invalidates region offsets.
        if !Arc::ptr_eq(&s.doc, current) {
            return Err("the list is stale: the file changed since the scan; scan again".to_string());
        }
        let regions: Vec<Region> = rows.iter().filter_map(|&i| s.regions.get(i).copied()).collect();
        if regions.is_empty() {
            return Err("no rows chosen".to_string());
        }
        Ok((s.tool, s.doc.clone(), regions))
    }

    /// Sets the status message displayed below the Scan/Cancel controls.
    pub fn say(&mut self, text: String) {
        self.message = text;
    }
}
