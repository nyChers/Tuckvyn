//! Plugin registry: combines built-in entries, discovered external plugins,
//! persisted enablement and the runtime limits, and exposes the high-level
//! operations used by the CLI and the application layer.

use std::path::Path;

use tuckvyn_format::FormatRegistry;

use crate::builtin::{
    BUILTIN_PLUGINS, BuiltinPlugin, BuiltinProbe, builtin_capabilities, builtin_plugin,
    builtin_probe,
};
use crate::config::{PluginConfig, PluginPaths, load_config, save_config};
use crate::discovery::{ExternalPlugin, PluginSource, discover_external};
use crate::error::PluginError;
use crate::manifest::{ABI_VERSION, PluginKind};
use crate::protocol::PluginRuntime;

/// Public description of one plugin, built-in or external.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginInfo {
    /// Unique plugin id (`builtin.zip`, `sample-tar-lister`, ...).
    pub id: String,
    /// Human-readable name.
    pub name: String,
    /// Plugin version (semantic version).
    pub version: String,
    /// `archive`, `codec` or `action`.
    pub kind: String,
    /// Comma-separated capabilities in fixed order: `read,list,extract,write`.
    pub capabilities: String,
    /// Whether the plugin is active. Built-ins are always enabled; external
    /// plugins are disabled by default and need explicit enablement, and an
    /// ABI-incompatible plugin is never enabled.
    pub enabled: bool,
    /// `builtin`, `user:<absolute dir>` or `bundled:<absolute dir>`.
    pub source: String,
    /// Whether the manifest ABI matches the host ABI (`"1"`).
    pub abi_ok: bool,
}

/// Result of `tuckvyn plugins test`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginTestReport {
    /// Plugin that was tested.
    pub id: String,
    /// Whether the test passed.
    pub ok: bool,
    /// Human-readable detail.
    pub message: String,
}

/// The plugin registry: built-in entries + discovered external plugins +
/// persisted configuration.
pub struct PluginRegistry {
    paths: PluginPaths,
    config: PluginConfig,
    external: Vec<ExternalPlugin>,
    errors: Vec<PluginError>,
    runtime: PluginRuntime,
    formats: FormatRegistry,
}

impl PluginRegistry {
    /// Load the configuration and discover plugins under `paths`.
    ///
    /// Configuration read/parse failures are returned as errors. Problems with
    /// individual plugin directories (missing or invalid manifest, unsafe
    /// entry, duplicate id, ...) are recorded in [`Self::errors`] and the
    /// affected directory is skipped. Discovery never executes plugin code.
    pub fn load(paths: PluginPaths) -> Result<Self, PluginError> {
        let config = load_config(&paths)?;
        let discovery = discover_external(&paths);
        let mut external = discovery.plugins;
        external.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        Ok(Self {
            paths,
            config,
            external,
            errors: discovery.errors,
            runtime: PluginRuntime::default(),
            formats: FormatRegistry::new(),
        })
    }

    /// Load using paths resolved from the current environment.
    pub fn load_default() -> Result<Self, PluginError> {
        Self::load(PluginPaths::from_env())
    }

    /// Paths this registry was loaded with.
    pub fn paths(&self) -> &PluginPaths {
        &self.paths
    }

    /// Problems found while scanning plugin directories.
    pub fn errors(&self) -> &[PluginError] {
        &self.errors
    }

    /// Runtime limits applied to external plugin processes.
    pub fn runtime(&self) -> &PluginRuntime {
        &self.runtime
    }

    /// Replace the runtime limits (for example a shorter timeout in tests).
    pub fn set_runtime(&mut self, runtime: PluginRuntime) {
        self.runtime = runtime;
    }

    /// All plugins: built-in entries first (in fixed order), then external
    /// plugins sorted by id.
    pub fn list(&self) -> Vec<PluginInfo> {
        let mut infos = Vec::with_capacity(BUILTIN_PLUGINS.len() + self.external.len());
        for plugin in BUILTIN_PLUGINS {
            let capabilities = builtin_capabilities(plugin, &self.formats);
            infos.push(PluginInfo {
                id: plugin.id.to_owned(),
                name: plugin.name.to_owned(),
                version: env!("CARGO_PKG_VERSION").to_owned(),
                kind: PluginKind::Archive.as_str().to_owned(),
                capabilities: capabilities.summary(),
                enabled: true,
                source: PluginSource::Builtin.label(),
                abi_ok: true,
            });
        }
        for plugin in &self.external {
            let manifest = &plugin.manifest;
            infos.push(PluginInfo {
                id: manifest.id.clone(),
                name: manifest.name.clone(),
                version: manifest.version.clone(),
                kind: manifest.kind.as_str().to_owned(),
                capabilities: manifest.capabilities.summary(),
                enabled: plugin.abi_ok && self.config.is_enabled(&manifest.id),
                source: plugin.source.label(),
                abi_ok: plugin.abi_ok,
            });
        }
        infos
    }

    /// Whether `id` is currently enabled. Unknown ids are reported as not
    /// enabled; built-in ids are always enabled.
    pub fn is_enabled(&self, id: &str) -> bool {
        if builtin_plugin(id).is_some() {
            return true;
        }
        self.external
            .iter()
            .find(|plugin| plugin.manifest.id == id)
            .is_some_and(|plugin| plugin.abi_ok && self.config.is_enabled(id))
    }

    /// Enable or disable an external plugin and persist the choice to
    /// `plugins.json`.
    ///
    /// Built-in plugins are always enabled and cannot be changed (enabling or
    /// disabling one fails with [`PluginError::BuiltinImmutable`] and writes
    /// nothing). Unknown ids fail with [`PluginError::NotFound`], and enabling
    /// an ABI-incompatible plugin fails with [`PluginError::AbiMismatch`].
    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<(), PluginError> {
        if builtin_plugin(id).is_some() {
            return Err(PluginError::BuiltinImmutable(id.to_owned()));
        }
        let plugin = self
            .external
            .iter()
            .find(|plugin| plugin.manifest.id == id)
            .ok_or_else(|| PluginError::NotFound(id.to_owned()))?;
        if enabled && !plugin.abi_ok {
            return Err(PluginError::AbiMismatch {
                id: id.to_owned(),
                found: plugin.manifest.abi.clone(),
                required: ABI_VERSION,
            });
        }
        let mut updated = self.config.clone();
        if enabled {
            updated.enabled.insert(id.to_owned(), true);
        } else {
            updated.enabled.remove(id);
        }
        save_config(&self.paths, &updated)?;
        self.config = updated;
        Ok(())
    }

    /// Look up a discovered external plugin by id (enabled or not).
    pub fn external(&self, id: &str) -> Option<&ExternalPlugin> {
        self.external.iter().find(|plugin| plugin.manifest.id == id)
    }

    /// Route `archive` to a built-in plugin using the shared format registry.
    pub fn probe_builtin(&self, archive: &Path) -> Result<Option<BuiltinProbe>, PluginError> {
        builtin_probe(archive, &self.formats)
    }

    /// Test a plugin.
    ///
    /// - Built-in plugin: without an archive, reports the formats it handles;
    ///   with an archive, probes the archive and checks that it routes to this
    ///   built-in entry.
    /// - External plugin: must be ABI-compatible and enabled; a fresh process
    ///   performs a `probe` handshake (or probes `archive`). A structured
    ///   plugin failure (`ok: false`) is reported as a failed
    ///   [`PluginTestReport`]; protocol, timeout and crash errors are returned
    ///   as `Err`.
    pub fn test(&self, id: &str, archive: Option<&Path>) -> Result<PluginTestReport, PluginError> {
        if let Some(plugin) = builtin_plugin(id) {
            return self.test_builtin(plugin, archive);
        }
        let plugin = self
            .external(id)
            .ok_or_else(|| PluginError::NotFound(id.to_owned()))?;
        if !plugin.abi_ok {
            return Err(PluginError::AbiMismatch {
                id: id.to_owned(),
                found: plugin.manifest.abi.clone(),
                required: ABI_VERSION,
            });
        }
        if !self.config.is_enabled(id) {
            return Err(PluginError::Disabled(id.to_owned()));
        }
        match plugin.probe(archive, &self.runtime) {
            Ok(format) => {
                let message = match (archive.is_some(), format) {
                    (true, Some(format)) => format!("probe succeeded (format: {format})"),
                    (true, None) => {
                        "probe succeeded (plugin did not recognise the archive format)".to_owned()
                    }
                    (false, Some(format)) => format!("handshake succeeded (format: {format})"),
                    (false, None) => "handshake succeeded".to_owned(),
                };
                Ok(PluginTestReport {
                    id: id.to_owned(),
                    ok: true,
                    message,
                })
            }
            Err(PluginError::Failed { code, message, .. }) => Ok(PluginTestReport {
                id: id.to_owned(),
                ok: false,
                message: format!("plugin reported [{code}] {message}"),
            }),
            Err(error) => Err(error),
        }
    }

    fn test_builtin(
        &self,
        plugin: &BuiltinPlugin,
        archive: Option<&Path>,
    ) -> Result<PluginTestReport, PluginError> {
        let Some(archive) = archive else {
            let formats: Vec<&'static str> =
                plugin.formats.iter().map(|format| format.name()).collect();
            return Ok(PluginTestReport {
                id: plugin.id.to_owned(),
                ok: true,
                message: format!("built-in plugin handles: {}", formats.join(", ")),
            });
        };
        match builtin_probe(archive, &self.formats)? {
            None => Ok(PluginTestReport {
                id: plugin.id.to_owned(),
                ok: false,
                message: "no built-in format recognised this archive".to_owned(),
            }),
            Some(BuiltinProbe { plugin_id, format }) if plugin_id == plugin.id => {
                Ok(PluginTestReport {
                    id: plugin.id.to_owned(),
                    ok: true,
                    message: format!(
                        "archive detected as {} and routed to {plugin_id}",
                        format.name()
                    ),
                })
            }
            Some(BuiltinProbe { plugin_id, format }) => Ok(PluginTestReport {
                id: plugin.id.to_owned(),
                ok: false,
                message: format!(
                    "archive detected as {} and routed to {plugin_id}, not {}",
                    format.name(),
                    plugin.id
                ),
            }),
        }
    }
}

/// List all plugins using the default environment-resolved paths.
pub fn list_plugins() -> Result<Vec<PluginInfo>, PluginError> {
    Ok(PluginRegistry::load_default()?.list())
}

/// Enable or disable an external plugin using the default paths, persisting
/// the choice to `plugins.json`.
pub fn set_plugin_enabled(id: &str, enabled: bool) -> Result<(), PluginError> {
    let mut registry = PluginRegistry::load(PluginPaths::from_env())?;
    registry.set_enabled(id, enabled)
}
