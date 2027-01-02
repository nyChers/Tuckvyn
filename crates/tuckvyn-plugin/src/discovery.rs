//! Plugin discovery: scan the user plugin directory and bundled directories
//! for `<id>/plugin.toml`, validate manifests and resolve entries.
//!
//! Discovery never executes plugin code. Invalid plugin directories are
//! skipped and reported through [`Discovery::errors`] so that one broken
//! plugin cannot hide the others.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::PluginPaths;
use crate::error::PluginError;
use crate::manifest::{ABI_VERSION, Manifest, resolve_entry};

/// File name of the manifest inside a plugin directory.
pub const MANIFEST_FILE_NAME: &str = "plugin.toml";

/// Where an external plugin was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginSource {
    /// Compiled into the host (not produced by discovery).
    Builtin,
    /// Installed by the user under the user plugins directory.
    User(PathBuf),
    /// Shipped alongside the application in a bundled plugins directory.
    Bundled(PathBuf),
}

impl PluginSource {
    /// Stable label used in [`crate::PluginInfo::source`].
    pub fn label(&self) -> String {
        match self {
            Self::Builtin => "builtin".to_owned(),
            Self::User(dir) => format!("user:{}", dir.display()),
            Self::Bundled(dir) => format!("bundled:{}", dir.display()),
        }
    }
}

/// A validated external plugin found on disk. Its manifest is valid, its
/// entry resolves to an executable inside the plugin directory, and it may
/// still be disabled or ABI-incompatible.
#[derive(Clone, Debug)]
pub struct ExternalPlugin {
    /// Parsed manifest.
    pub manifest: Manifest,
    /// Absolute plugin directory (the directory containing `plugin.toml`).
    pub dir: PathBuf,
    /// Canonical executable path resolved from `manifest.entry`.
    pub entry: PathBuf,
    /// Where the plugin was discovered.
    pub source: PluginSource,
    /// Whether `manifest.abi` matches [`ABI_VERSION`].
    pub abi_ok: bool,
}

/// Result of scanning all plugin directories.
#[derive(Debug, Default)]
pub struct Discovery {
    /// Valid external plugins; the user directory wins over bundled
    /// directories when ids collide.
    pub plugins: Vec<ExternalPlugin>,
    /// Problems found while scanning; the affected directories are skipped.
    pub errors: Vec<PluginError>,
}

/// Discover external plugins under `paths.user_dir` first, then each of
/// `paths.builtin_dirs`. Missing directories are ignored.
pub fn discover_external(paths: &PluginPaths) -> Discovery {
    let mut discovery = Discovery::default();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    let mut search: Vec<(&Path, bool)> = Vec::with_capacity(1 + paths.builtin_dirs.len());
    search.push((paths.user_dir.as_path(), true));
    for dir in &paths.builtin_dirs {
        search.push((dir.as_path(), false));
    }

    for (root, is_user) in search {
        let entries = match fs::read_dir(root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => {
                discovery.errors.push(PluginError::io(
                    format!("could not read plugin directory {}", root.display()),
                    error,
                ));
                continue;
            }
        };

        let mut candidates: Vec<PathBuf> = Vec::new();
        for entry in entries {
            match entry {
                Ok(entry) => candidates.push(entry.path()),
                Err(error) => discovery.errors.push(PluginError::io(
                    format!("could not read an entry of {}", root.display()),
                    error,
                )),
            }
        }
        candidates.sort();

        for candidate in candidates {
            // Follow symlinks for the plugin directory itself; the entry
            // inside it is confined to the canonical plugin directory.
            match fs::metadata(&candidate) {
                Ok(metadata) if metadata.is_dir() => {}
                Ok(_) => continue,
                Err(error) => {
                    discovery.errors.push(PluginError::io(
                        format!("could not inspect {}", candidate.display()),
                        error,
                    ));
                    continue;
                }
            }

            let manifest_path = candidate.join(MANIFEST_FILE_NAME);
            let text = match fs::read_to_string(&manifest_path) {
                Ok(text) => text,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    discovery.errors.push(PluginError::Manifest {
                        path: manifest_path,
                        message: format!("{MANIFEST_FILE_NAME} not found"),
                    });
                    continue;
                }
                Err(error) => {
                    discovery.errors.push(PluginError::io(
                        format!("could not read {}", manifest_path.display()),
                        error,
                    ));
                    continue;
                }
            };

            let manifest = match Manifest::parse(&text, &manifest_path) {
                Ok(manifest) => manifest,
                Err(error) => {
                    discovery.errors.push(error);
                    continue;
                }
            };

            let dir_name = candidate
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            if dir_name != manifest.id {
                discovery.errors.push(PluginError::Manifest {
                    path: manifest_path,
                    message: format!(
                        "directory name '{dir_name}' does not match manifest id '{}'",
                        manifest.id
                    ),
                });
                continue;
            }

            if seen.contains(&manifest.id) {
                discovery.errors.push(PluginError::Manifest {
                    path: manifest_path,
                    message: format!(
                        "duplicate plugin id '{}' (a plugin with this id was already found)",
                        manifest.id
                    ),
                });
                continue;
            }

            let abs_dir = std::path::absolute(&candidate).unwrap_or_else(|_| candidate.clone());
            let entry = match resolve_entry(&abs_dir, &manifest.entry) {
                Ok(entry) => entry,
                Err(error) => {
                    discovery.errors.push(error);
                    continue;
                }
            };

            let source = if is_user {
                PluginSource::User(abs_dir.clone())
            } else {
                PluginSource::Bundled(abs_dir.clone())
            };
            let abi_ok = manifest.abi == ABI_VERSION;
            seen.insert(manifest.id.clone());
            discovery.plugins.push(ExternalPlugin {
                manifest,
                dir: abs_dir,
                entry,
                source,
                abi_ok,
            });
        }
    }

    discovery
}
