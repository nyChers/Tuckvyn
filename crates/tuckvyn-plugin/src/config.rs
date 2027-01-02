//! Plugin locations (platform config dirs + environment overrides) and the
//! persisted enable/disable configuration.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::PluginError;

/// Version of the JSON configuration file format.
pub const CONFIG_VERSION: u32 = 1;

/// File name of the persisted configuration inside the config root.
pub const CONFIG_FILE_NAME: &str = "plugins.json";

/// Directory name holding user plugins inside the config root.
pub const PLUGINS_DIR_NAME: &str = "plugins";

/// Environment variable overriding the plugin configuration root directory
/// (`plugins.json` and the default user plugins directory live here).
pub const ENV_CONFIG_DIR: &str = "TUCKUYN_PLUGIN_CONFIG_DIR";
/// Environment variable overriding the user plugins directory.
pub const ENV_PLUGINS_DIR: &str = "TUCKUYN_PLUGINS_DIR";
/// Environment variable adding bundled plugin directories (path-list syntax).
pub const ENV_BUILTIN_PLUGIN_DIRS: &str = "TUCKUYN_BUILTIN_PLUGINS_DIRS";

/// Resolved filesystem locations used by plugin discovery and configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginPaths {
    /// Path of `plugins.json`.
    pub config_file: PathBuf,
    /// Directory holding user-installed plugins (`<id>/plugin.toml`).
    pub user_dir: PathBuf,
    /// Additional read-only directories holding bundled plugins, searched
    /// after the user directory.
    pub builtin_dirs: Vec<PathBuf>,
}

impl PluginPaths {
    /// Resolve paths from the current environment.
    ///
    /// Defaults:
    /// - Windows: `%APPDATA%\tuckvyn`
    /// - Linux/macOS and other Unix: `$XDG_CONFIG_HOME/tuckvyn` or
    ///   `~/.config/tuckvyn`
    ///
    /// The configuration file is `<root>/plugins.json`; the user plugin
    /// directory is `<root>/plugins`. `TUCKUYN_PLUGIN_CONFIG_DIR`,
    /// `TUCKUYN_PLUGINS_DIR` and `TUCKUYN_BUILTIN_PLUGINS_DIRS` override these.
    /// A `plugins` directory next to the running executable is always searched
    /// last as a bundled plugin directory.
    pub fn from_env() -> Self {
        let root = non_empty_env(ENV_CONFIG_DIR)
            .map(PathBuf::from)
            .unwrap_or_else(|| default_config_root().join("tuckvyn"));
        let config_file = root.join(CONFIG_FILE_NAME);
        let user_dir = non_empty_env(ENV_PLUGINS_DIR)
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join(PLUGINS_DIR_NAME));

        let mut builtin_dirs: Vec<PathBuf> = Vec::new();
        if let Some(list) = non_empty_env(ENV_BUILTIN_PLUGIN_DIRS) {
            for dir in env::split_paths(&list) {
                if !dir.as_os_str().is_empty() && !builtin_dirs.contains(&dir) {
                    builtin_dirs.push(dir);
                }
            }
        }
        if let Some(exe_dir) = env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
        {
            let bundled = exe_dir.join(PLUGINS_DIR_NAME);
            if !builtin_dirs.contains(&bundled) {
                builtin_dirs.push(bundled);
            }
        }

        Self {
            config_file,
            user_dir,
            builtin_dirs,
        }
    }

    /// Paths rooted at an arbitrary directory: `root/plugins.json`,
    /// `root/plugins`, no bundled directories. Useful for tests and embedding.
    pub fn for_root(root: &Path) -> Self {
        Self {
            config_file: root.join(CONFIG_FILE_NAME),
            user_dir: root.join(PLUGINS_DIR_NAME),
            builtin_dirs: Vec::new(),
        }
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

/// Platform-specific base directory under which `tuckvyn/` is created.
fn default_config_root() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(appdata) = non_empty_env("APPDATA") {
            return PathBuf::from(appdata);
        }
        if let Some(profile) = non_empty_env("USERPROFILE") {
            return PathBuf::from(profile).join("AppData").join("Roaming");
        }
    }
    #[cfg(unix)]
    {
        if let Some(xdg) = non_empty_env("XDG_CONFIG_HOME") {
            return PathBuf::from(xdg);
        }
        if let Some(home) = non_empty_env("HOME") {
            return PathBuf::from(home).join(".config");
        }
    }
    env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Persisted enable/disable state. Only enabled external plugins are stored
/// (`true` entries); anything absent is disabled.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginConfig {
    /// Configuration format version; must equal [`CONFIG_VERSION`].
    #[serde(default = "default_config_version")]
    pub version: u32,
    /// Plugin id → enabled flag. Only `true` values are persisted.
    #[serde(default)]
    pub enabled: BTreeMap<String, bool>,
}

fn default_config_version() -> u32 {
    CONFIG_VERSION
}

impl Default for PluginConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            enabled: BTreeMap::new(),
        }
    }
}

impl PluginConfig {
    /// Whether the external plugin `id` is explicitly enabled.
    pub fn is_enabled(&self, id: &str) -> bool {
        self.enabled.get(id).copied().unwrap_or(false)
    }
}

/// Load the configuration file. A missing file yields the default (everything
/// disabled); malformed JSON or an unsupported version is an error.
pub fn load_config(paths: &PluginPaths) -> Result<PluginConfig, PluginError> {
    let text = match fs::read_to_string(&paths.config_file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(PluginConfig::default()),
        Err(error) => {
            return Err(PluginError::io(
                format!("could not read {}", paths.config_file.display()),
                error,
            ));
        }
    };
    let config: PluginConfig =
        serde_json::from_str(&text).map_err(|error| PluginError::Config {
            path: paths.config_file.clone(),
            message: format!("malformed JSON: {error}"),
        })?;
    if config.version != CONFIG_VERSION {
        return Err(PluginError::Config {
            path: paths.config_file.clone(),
            message: format!(
                "unsupported configuration version {} (expected {CONFIG_VERSION})",
                config.version
            ),
        });
    }
    Ok(config)
}

/// Persist the configuration atomically (write a temporary sibling file, then
/// rename it over the target). Only `true` entries are written.
pub fn save_config(paths: &PluginPaths, config: &PluginConfig) -> Result<(), PluginError> {
    let normalized = PluginConfig {
        version: CONFIG_VERSION,
        enabled: config
            .enabled
            .iter()
            .filter(|(_, enabled)| **enabled)
            .map(|(id, _)| (id.clone(), true))
            .collect(),
    };
    let mut text =
        serde_json::to_string_pretty(&normalized).map_err(|error| PluginError::Config {
            path: paths.config_file.clone(),
            message: format!("could not serialize configuration: {error}"),
        })?;
    text.push('\n');

    if let Some(parent) = paths.config_file.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|error| {
                PluginError::io(
                    format!("could not create config directory {}", parent.display()),
                    error,
                )
            })?;
        }
    }

    let file_name = paths
        .config_file
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_else(|| CONFIG_FILE_NAME.into());
    let mut temp_name = file_name;
    temp_name.push(format!(".tmp-{}", std::process::id()));
    let temp_path = paths.config_file.with_file_name(temp_name);

    fs::write(&temp_path, text.as_bytes()).map_err(|error| {
        PluginError::io(format!("could not write {}", temp_path.display()), error)
    })?;
    if let Err(error) = fs::rename(&temp_path, &paths.config_file) {
        let _ = fs::remove_file(&temp_path);
        return Err(PluginError::io(
            format!("could not replace {}", paths.config_file.display()),
            error,
        ));
    }
    Ok(())
}
