//! S5.2 (#1695): the Windows `wavcraft.com` console companion, the release workflow and the three
//! checks wired into CI.
//!
//! Workflow tests parse YAML (`yaml-rust2`) and inspect only live structure (ignoring comments,
//! `if: false`, and `continue-on-error: true`). Companion behaviour tests run on Windows only;
//! source checks run everywhere.

#[path = "companion_cli/ci_checks.rs"]
mod ci_checks;
#[cfg(windows)]
#[path = "companion_cli/companion_exec_tests.rs"]
mod companion_exec_tests;
#[cfg(windows)]
#[path = "companion_cli/companion_helpers.rs"]
mod companion_helpers;
#[cfg(windows)]
#[path = "companion_cli/companion_io_tests.rs"]
mod companion_io_tests;
#[path = "companion_cli/companion_source.rs"]
mod companion_source;
#[path = "companion_cli/release_bundle_tests.rs"]
mod release_bundle_tests;
#[path = "companion_cli/release_filters.rs"]
mod release_filters;
#[path = "companion_cli/release_security_tests.rs"]
mod release_security_tests;
#[path = "companion_cli/yaml_helpers.rs"]
mod yaml_helpers;
