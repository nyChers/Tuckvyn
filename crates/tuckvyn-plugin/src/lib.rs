//! Tuckvyn plugin system.
//!
//! Two layers exist:
//!
//! - **Built-in plugins** ([`BUILTIN_PLUGINS`]) are descriptors over the
//!   formats compiled into Tuckvyn. They delegate probing and routing to the
//!   shared [`tuckvyn_format::FormatRegistry`], so the existing ZIP/TAR/GZ/7z
//!   behavior (in both the `hp` and `mode-rust` codec variants) is unchanged.
//! - **External process plugins** are discovered from
//!   `%APPDATA%/tuckvyn/plugins/<id>/` (XDG equivalent on Linux/macOS), each
//!   with a `plugin.toml` manifest and an executable entry. They speak
//!   protocol v1: JSON Lines over stdio, one fresh process per request, with a
//!   30 s timeout and a 4 MiB response line limit.
//!
//! External plugins are disabled by default and must be enabled explicitly;
//! the choice is persisted as JSON. Manifests and entry paths are validated
//! (no `..`, no absolute paths, no symlink escape), and a manifest whose ABI
//! does not match the host is listed with `abi_ok = false` and stays disabled.
//!
//! See `docs/design/adr-plugin-system.md` for the decision record, protocol
//! specification, error code table and security boundary.

pub mod builtin;
pub mod config;
pub mod discovery;
pub mod error;
pub mod manifest;
pub mod protocol;
pub mod registry;

pub use builtin::{
    BUILTIN_PLUGINS, BuiltinPlugin, BuiltinProbe, builtin_capabilities, builtin_plugin,
    builtin_probe, route_format,
};
pub use config::{
    CONFIG_FILE_NAME, CONFIG_VERSION, DEPRECATED_ENV_BUILTIN_PLUGIN_DIRS,
    DEPRECATED_ENV_CONFIG_DIR, DEPRECATED_ENV_PLUGINS_DIR, ENV_BUILTIN_PLUGIN_DIRS, ENV_CONFIG_DIR,
    ENV_PLUGINS_DIR, PLUGINS_DIR_NAME, PluginConfig, PluginPaths, load_config, save_config,
};
pub use discovery::{
    Discovery, ExternalPlugin, MANIFEST_FILE_NAME, PluginSource, discover_external,
};
pub use error::PluginError;
pub use manifest::{
    ABI_VERSION, Capabilities, Manifest, PluginKind, resolve_entry, validate_entry_path,
    validate_id,
};
pub use protocol::{
    DEFAULT_MAX_RESPONSE_BYTES, DEFAULT_TIMEOUT, DEPRECATED_ENV_PLUGIN_ID, DEPRECATED_ENV_PROTOCOL,
    ENV_PLUGIN_ID, ENV_PROTOCOL, ExtractOutcome, MAX_STDERR_BYTES, PROTOCOL_VERSION, PluginEntry,
    PluginOp, PluginOutcome, PluginRequest, PluginRuntime, validate_archive_entry,
};
pub use registry::{
    PluginInfo, PluginRegistry, PluginTestReport, list_plugins, set_plugin_enabled,
};
