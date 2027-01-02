//! Error type for the plugin subsystem.
//!
//! Every variant maps to a stable `E_PLUGIN_*` code via [`PluginError::code`];
//! the CLI, the GUI adapter layer and tests rely on those codes.

use std::path::PathBuf;
use std::time::Duration;

use thiserror::Error;

/// Errors raised by manifest loading, discovery, enablement and external
/// plugin execution.
#[derive(Debug, Error)]
pub enum PluginError {
    /// A filesystem or process-spawn operation failed.
    #[error("plugin I/O error: {context}: {source}")]
    Io {
        /// What was being attempted.
        context: String,
        /// Underlying operating system error.
        #[source]
        source: std::io::Error,
    },

    /// A `plugin.toml` manifest is missing, malformed or violates a rule.
    #[error("invalid plugin manifest {path}: {message}")]
    Manifest {
        /// Path of the offending manifest.
        path: PathBuf,
        /// Human-readable reason.
        message: String,
    },

    /// No built-in or external plugin has this id.
    #[error("plugin not found: {0}")]
    NotFound(String),

    /// The plugin exists but is disabled; it must be enabled explicitly.
    #[error("plugin '{0}' is disabled; enable it explicitly with `tuckvyn plugins enable {0}`")]
    Disabled(String),

    /// The plugin manifest declares an ABI the host does not support.
    #[error("plugin '{id}' requires ABI '{found}', host supports ABI '{required}'")]
    AbiMismatch {
        /// Plugin id.
        id: String,
        /// ABI string found in the manifest.
        found: String,
        /// ABI string supported by this host.
        required: &'static str,
    },

    /// A manifest entry or archive entry path is absolute, traverses upward or
    /// resolves outside the directory it is confined to.
    #[error("unsafe plugin path: {0}")]
    UnsafePath(String),

    /// Built-in plugins are compiled in and cannot be enabled or disabled.
    #[error("plugin '{0}' is built in and is always enabled")]
    BuiltinImmutable(String),

    /// The plugin entry file is missing, is not a file, or is not executable.
    #[error("plugin entry is missing or not executable: {0}")]
    EntryMissing(PathBuf),

    /// The plugin answered with a structured `ok: false` response.
    #[error("plugin '{id}' failed [{code}]: {message}")]
    Failed {
        /// Plugin id.
        id: String,
        /// Error code chosen by the plugin (for example `E_NOT_FOUND`).
        code: String,
        /// Human-readable message from the plugin.
        message: String,
    },

    /// The plugin violated the JSON Lines protocol.
    #[error("plugin '{id}' protocol error: {message}")]
    Protocol {
        /// Plugin id.
        id: String,
        /// What was wrong with the exchange.
        message: String,
    },

    /// The plugin did not answer within the runtime timeout.
    #[error("plugin '{id}' timed out after {timeout:?}")]
    Timeout {
        /// Plugin id.
        id: String,
        /// Timeout that elapsed.
        timeout: Duration,
    },

    /// The plugin process exited abnormally.
    #[error("plugin '{id}' exited abnormally ({status}){stderr}")]
    Crashed {
        /// Plugin id.
        id: String,
        /// Process exit status or signal description.
        status: String,
        /// Captured stderr (bounded), rendered as `; stderr: ...` when non-empty.
        stderr: String,
    },

    /// The persisted plugin configuration could not be read or written.
    #[error("invalid plugin configuration {path}: {message}")]
    Config {
        /// Path of the configuration file.
        path: PathBuf,
        /// Human-readable reason.
        message: String,
    },
}

impl PluginError {
    /// Stable machine-readable error code (`E_PLUGIN_*`).
    pub fn code(&self) -> &'static str {
        match self {
            Self::Io { .. } => "E_PLUGIN_IO",
            Self::Manifest { .. } => "E_PLUGIN_MANIFEST",
            Self::NotFound(_) => "E_PLUGIN_NOT_FOUND",
            Self::Disabled(_) => "E_PLUGIN_DISABLED",
            Self::AbiMismatch { .. } => "E_PLUGIN_ABI",
            Self::UnsafePath(_) => "E_PLUGIN_PATH",
            Self::BuiltinImmutable(_) => "E_PLUGIN_BUILTIN",
            Self::EntryMissing(_) => "E_PLUGIN_ENTRY",
            Self::Failed { .. } => "E_PLUGIN_FAILED",
            Self::Protocol { .. } => "E_PLUGIN_PROTOCOL",
            Self::Timeout { .. } => "E_PLUGIN_TIMEOUT",
            Self::Crashed { .. } => "E_PLUGIN_CRASHED",
            Self::Config { .. } => "E_PLUGIN_CONFIG",
        }
    }

    /// Convenience constructor for I/O failures with context.
    pub(crate) fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }
}
