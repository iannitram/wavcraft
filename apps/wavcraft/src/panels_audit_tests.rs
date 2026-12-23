//! The docked panels after the design audit: every control within a narrow dock, empty panels that
//! offer their command, and a question before anything saved is deleted.
//!
//! The panels are drawn through the real window at the size of a dock, with headless egui frames.

use super::*;
use std::path::{Path, PathBuf};

#[path = "panels_audit_tests/buttons.rs"]
mod buttons;
#[path = "panels_audit_tests/docked.rs"]
mod docked;
#[path = "panels_audit_tests/harness.rs"]
mod harness;
#[path = "panels_audit_tests/saved.rs"]
mod saved;

use harness::*;
