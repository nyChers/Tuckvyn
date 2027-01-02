//! Built-in plugin registry.
//!
//! The archive formats that ship with Tuckvyn (ZIP, TAR/TAR.*, GZ/BZ2/XZ/ZST,
//! 7z) are exposed as four built-in plugin entries. They are descriptors over
//! the existing [`FormatRegistry`]: probing and routing delegate to the same
//! factory registry the dual-variant (`hp` / `mode-rust`) codec suite uses, so
//! built-in plugin entries never change archive behavior.

use std::path::Path;

use tuckvyn_core::{ArchiveError, FormatCapabilities, FormatId};
use tuckvyn_format::FormatRegistry;

use crate::error::PluginError;
use crate::manifest::Capabilities;

/// A built-in plugin descriptor.
#[derive(Clone, Copy, Debug)]
pub struct BuiltinPlugin {
    /// Stable id, e.g. `builtin.zip`.
    pub id: &'static str,
    /// Human-readable name.
    pub name: &'static str,
    /// Short description.
    pub description: &'static str,
    /// Formats routed to this plugin entry.
    pub formats: &'static [FormatId],
}

/// The four built-in archive plugin entries, in display order.
pub const BUILTIN_PLUGINS: &[BuiltinPlugin] = &[
    BuiltinPlugin {
        id: "builtin.zip",
        name: "ZIP",
        description: "ZIP archive support (built in)",
        formats: &[FormatId::Zip],
    },
    BuiltinPlugin {
        id: "builtin.tar",
        name: "TAR",
        description: "TAR and compressed TAR (tar.gz/tgz, tar.bz2, tar.xz, tar.zst) support (built in)",
        formats: &[
            FormatId::Tar,
            FormatId::TarGz,
            FormatId::TarBz2,
            FormatId::TarXz,
            FormatId::TarZst,
        ],
    },
    BuiltinPlugin {
        id: "builtin.gz",
        name: "GZ",
        description: "Single-stream compression (gz, bz2, xz, zst, lz4) support (built in)",
        formats: &[
            FormatId::Gz,
            FormatId::Bz2,
            FormatId::Xz,
            FormatId::Zstd,
            FormatId::Lz4,
        ],
    },
    BuiltinPlugin {
        id: "builtin.7z",
        name: "7z",
        description: "7z archive support (built in)",
        formats: &[FormatId::SevenZ],
    },
];

/// Result of routing an archive to a built-in plugin entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltinProbe {
    /// Built-in plugin id that handles the detected format.
    pub plugin_id: &'static str,
    /// Detected format.
    pub format: FormatId,
}

/// Look up a built-in plugin by id.
pub fn builtin_plugin(id: &str) -> Option<&'static BuiltinPlugin> {
    BUILTIN_PLUGINS.iter().find(|plugin| plugin.id == id)
}

/// Built-in plugin id that routes `format`, or `None` for formats without a
/// built-in entry (currently RAR, which has no factory in this build).
pub fn route_format(format: FormatId) -> Option<&'static str> {
    BUILTIN_PLUGINS
        .iter()
        .find(|plugin| plugin.formats.contains(&format))
        .map(|plugin| plugin.id)
}

/// Aggregate the declared capabilities of all formats handled by `plugin`.
pub fn builtin_capabilities(plugin: &BuiltinPlugin, formats: &FormatRegistry) -> Capabilities {
    let mut caps = Capabilities::default();
    let mut any_registered = false;
    for &format in plugin.formats {
        if let Some(FormatCapabilities {
            can_read,
            can_write,
            ..
        }) = formats.capabilities(format)
        {
            any_registered = true;
            if can_read {
                caps.read = true;
                caps.list = true;
                caps.extract = true;
            }
            if can_write {
                caps.write = true;
            }
        }
    }
    if !any_registered {
        // Defensive fallback: the built-in archive entries read archives even
        // if a build somehow registered none of their formats.
        caps.read = true;
        caps.list = true;
        caps.extract = true;
    }
    caps
}

/// Probe `archive` through the shared format registry and route the detected
/// format to a built-in plugin entry.
///
/// Returns `Ok(None)` when no format claims the file. An I/O failure while
/// reading the head of the file is reported as [`PluginError::Io`].
pub fn builtin_probe(
    archive: &Path,
    formats: &FormatRegistry,
) -> Result<Option<BuiltinProbe>, PluginError> {
    match formats.probe(archive) {
        Ok(factory) => {
            let format = factory.id();
            Ok(route_format(format).map(|plugin_id| BuiltinProbe { plugin_id, format }))
        }
        Err(ArchiveError::UnsupportedFormat) => Ok(None),
        Err(error) => Err(PluginError::io(
            format!("could not probe {}", archive.display()),
            std::io::Error::from(error),
        )),
    }
}
