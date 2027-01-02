//! Plugin facade exposed to front ends (GUI, CLI, tests).
//!
//! This is the stable application-layer contract for the plugin page and the
//! `tuckvyn plugins` command:
//!
//! - [`plugins`] lists the four built-in entries (`builtin.zip`, `builtin.tar`,
//!   `builtin.gz`, `builtin.7z`; always enabled) followed by discovered
//!   external plugins sorted by id.
//! - [`set_plugin_enabled`] enables or disables an external plugin and
//!   persists the choice in `plugins.json`. Built-in entries cannot be
//!   changed (`E_PLUGIN_BUILTIN`); enabling a plugin whose ABI does not match
//!   fails with `E_PLUGIN_ABI` (the plugin is still listed with
//!   `abi_ok = false` and stays disabled).
//! - [`test_plugin`] runs a handshake/probe for an external plugin (it must be
//!   enabled) or checks format routing for a built-in entry.
//!
//! Errors are [`PluginError`] values carrying a stable `E_PLUGIN_*` code via
//! [`PluginError::code`]. Discovery problems never fail [`plugins`]: they are
//! collected in the registry and the affected plugin directory is skipped.

use std::path::Path;

pub use tuckvyn_plugin::{PluginError, PluginInfo, PluginTestReport};
use tuckvyn_plugin::{PluginPaths, PluginRegistry};

/// List all plugins using the default environment-resolved locations.
///
/// The order is stable: the four built-in entries first, then external
/// plugins sorted by id. External plugins are disabled unless explicitly
/// enabled in `plugins.json`, and a plugin with a mismatched ABI is always
/// reported as disabled with `abi_ok = false`.
pub fn plugins() -> Result<Vec<PluginInfo>, PluginError> {
    tuckvyn_plugin::list_plugins()
}

/// Enable or disable an external plugin and persist the choice.
///
/// Fails with `E_PLUGIN_BUILTIN` for built-in ids, `E_PLUGIN_NOT_FOUND` for
/// unknown ids, `E_PLUGIN_ABI` when enabling an ABI-incompatible plugin, and
/// `E_PLUGIN_IO` / `E_PLUGIN_CONFIG` when the configuration cannot be
/// persisted or read.
pub fn set_plugin_enabled(id: &str, enabled: bool) -> Result<(), PluginError> {
    tuckvyn_plugin::set_plugin_enabled(id, enabled)
}

/// Test one plugin.
///
/// For an external plugin the plugin must be ABI-compatible and enabled, and
/// a fresh process performs the `probe` handshake (or probes `archive` when
/// given). For a built-in plugin, `archive = None` reports the formats it
/// handles and `Some(archive)` checks that the archive routes to this entry.
pub fn test_plugin(id: &str, archive: Option<&Path>) -> Result<PluginTestReport, PluginError> {
    PluginRegistry::load(PluginPaths::from_env())?.test(id, archive)
}
