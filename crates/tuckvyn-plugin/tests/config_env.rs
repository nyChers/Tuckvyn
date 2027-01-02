//! Environment overrides for the plugin locations (`config.rs`).
//!
//! The preferred names are `TUCKVYN_PLUGIN_CONFIG_DIR`, `TUCKVYN_PLUGINS_DIR`
//! and `TUCKVYN_BUILTIN_PLUGINS_DIRS`. The original `TUCKUYN_*` spellings are
//! kept as deprecated aliases: the new name wins when both are set, and the
//! old name is used as a fallback when the new one is unset or empty.
//!
//! Environment variables are process-global, so every test in this binary
//! holds `ENV_LOCK` for its whole body and restores the original values.

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use tuckvyn_plugin::{
    DEPRECATED_ENV_BUILTIN_PLUGIN_DIRS, DEPRECATED_ENV_CONFIG_DIR, DEPRECATED_ENV_PLUGINS_DIR,
    ENV_BUILTIN_PLUGIN_DIRS, ENV_CONFIG_DIR, ENV_PLUGINS_DIR, PluginPaths,
};

static ENV_LOCK: Mutex<()> = Mutex::new(());

const ALL_VARS: [&str; 6] = [
    ENV_CONFIG_DIR,
    DEPRECATED_ENV_CONFIG_DIR,
    ENV_PLUGINS_DIR,
    DEPRECATED_ENV_PLUGINS_DIR,
    ENV_BUILTIN_PLUGIN_DIRS,
    DEPRECATED_ENV_BUILTIN_PLUGIN_DIRS,
];

/// Clears every plugin-location variable for the duration of a test and
/// restores the original values on drop.
struct CleanEnv {
    saved: Vec<(&'static str, Option<OsString>)>,
    _guard: MutexGuard<'static, ()>,
}

impl CleanEnv {
    fn new() -> Self {
        let guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let saved = ALL_VARS
            .iter()
            .map(|name| (*name, env::var_os(name)))
            .collect();
        for name in ALL_VARS {
            // SAFETY: every test in this file holds `ENV_LOCK` while mutating.
            unsafe { env::remove_var(name) };
        }
        Self {
            saved,
            _guard: guard,
        }
    }

    fn set(&self, name: &str, value: impl AsRef<OsStr>) {
        // SAFETY: every test in this file holds `ENV_LOCK` while mutating.
        unsafe { env::set_var(name, value) };
    }

    fn set_path(&self, name: &str, path: &Path) {
        self.set(name, path.as_os_str());
    }
}

impl Drop for CleanEnv {
    fn drop(&mut self) {
        for (name, value) in &self.saved {
            // SAFETY: every test in this file holds `ENV_LOCK` while mutating.
            unsafe {
                match value {
                    Some(value) => env::set_var(name, value),
                    None => env::remove_var(name),
                }
            }
        }
    }
}

fn scratch_root(tag: &str) -> PathBuf {
    env::temp_dir().join(format!("tuckvyn-plugin-config-env-{tag}"))
}

/// The user-facing constants use the `TUCKVYN_*` spelling; the legacy
/// `TUCKUYN_*` names are still exported as deprecated aliases.
#[test]
fn env_constants_use_the_tuckvyn_prefix() {
    assert_eq!(ENV_CONFIG_DIR, "TUCKVYN_PLUGIN_CONFIG_DIR");
    assert_eq!(ENV_PLUGINS_DIR, "TUCKVYN_PLUGINS_DIR");
    assert_eq!(ENV_BUILTIN_PLUGIN_DIRS, "TUCKVYN_BUILTIN_PLUGINS_DIRS");
    assert_eq!(DEPRECATED_ENV_CONFIG_DIR, "TUCKUYN_PLUGIN_CONFIG_DIR");
    assert_eq!(DEPRECATED_ENV_PLUGINS_DIR, "TUCKUYN_PLUGINS_DIR");
    assert_eq!(
        DEPRECATED_ENV_BUILTIN_PLUGIN_DIRS,
        "TUCKUYN_BUILTIN_PLUGINS_DIRS"
    );
}

#[test]
fn new_env_names_override_every_plugin_location() {
    let env = CleanEnv::new();
    let root = scratch_root("new");
    let bundled_a = root.join("bundled-a");
    let bundled_b = root.join("bundled-b");

    env.set_path(ENV_CONFIG_DIR, &root);
    env.set_path(ENV_PLUGINS_DIR, &root.join("custom-plugins"));
    env.set(
        ENV_BUILTIN_PLUGIN_DIRS,
        env::join_paths([&bundled_a, &bundled_b]).expect("join builtin plugin dirs"),
    );

    let paths = PluginPaths::from_env();
    assert_eq!(paths.config_file, root.join("plugins.json"));
    assert_eq!(paths.user_dir, root.join("custom-plugins"));
    assert_eq!(paths.builtin_dirs.first(), Some(&bundled_a));
    assert_eq!(paths.builtin_dirs.get(1), Some(&bundled_b));
}

/// Regression test for the v0.2 naming cleanup: scripts and documents that
/// still use the original `TUCKUYN_*` spellings keep working.
#[test]
fn deprecated_env_aliases_are_still_honoured() {
    let env = CleanEnv::new();
    let root = scratch_root("legacy");
    let bundled = root.join("bundled");

    env.set_path(DEPRECATED_ENV_CONFIG_DIR, &root);
    env.set_path(DEPRECATED_ENV_PLUGINS_DIR, &root.join("legacy-plugins"));
    env.set_path(DEPRECATED_ENV_BUILTIN_PLUGIN_DIRS, &bundled);

    let paths = PluginPaths::from_env();
    assert_eq!(paths.config_file, root.join("plugins.json"));
    assert_eq!(paths.user_dir, root.join("legacy-plugins"));
    assert_eq!(paths.builtin_dirs.first(), Some(&bundled));
}

#[test]
fn new_env_name_wins_when_both_spellings_are_set() {
    let env = CleanEnv::new();
    let new_root = scratch_root("both-new");
    let old_root = scratch_root("both-legacy");
    let new_bundled = new_root.join("bundled");
    let old_bundled = old_root.join("bundled");

    env.set_path(ENV_CONFIG_DIR, &new_root);
    env.set_path(DEPRECATED_ENV_CONFIG_DIR, &old_root);
    env.set_path(ENV_PLUGINS_DIR, &new_root.join("plugins-new"));
    env.set_path(DEPRECATED_ENV_PLUGINS_DIR, &old_root.join("plugins-legacy"));
    env.set_path(ENV_BUILTIN_PLUGIN_DIRS, &new_bundled);
    env.set_path(DEPRECATED_ENV_BUILTIN_PLUGIN_DIRS, &old_bundled);

    let paths = PluginPaths::from_env();
    assert_eq!(paths.config_file, new_root.join("plugins.json"));
    assert_eq!(paths.user_dir, new_root.join("plugins-new"));
    assert_eq!(paths.builtin_dirs.first(), Some(&new_bundled));
    assert!(!paths.builtin_dirs.contains(&old_bundled));
}

#[test]
fn deprecated_alias_is_the_fallback_when_new_name_is_empty() {
    let env = CleanEnv::new();
    let root = scratch_root("empty-new");
    let bundled = root.join("bundled");

    env.set(ENV_CONFIG_DIR, "");
    env.set_path(DEPRECATED_ENV_CONFIG_DIR, &root);
    env.set(ENV_PLUGINS_DIR, "");
    env.set_path(DEPRECATED_ENV_PLUGINS_DIR, &root.join("legacy-plugins"));
    env.set(ENV_BUILTIN_PLUGIN_DIRS, "");
    env.set_path(DEPRECATED_ENV_BUILTIN_PLUGIN_DIRS, &bundled);

    let paths = PluginPaths::from_env();
    assert_eq!(paths.config_file, root.join("plugins.json"));
    assert_eq!(paths.user_dir, root.join("legacy-plugins"));
    assert_eq!(paths.builtin_dirs.first(), Some(&bundled));
}

#[test]
fn without_overrides_defaults_are_rooted_under_tuckvyn() {
    let _env = CleanEnv::new();
    let paths = PluginPaths::from_env();
    assert_eq!(
        paths.config_file.file_name().and_then(|name| name.to_str()),
        Some("plugins.json")
    );
    let root = paths
        .config_file
        .parent()
        .expect("config file has a parent");
    assert_eq!(
        root.file_name().and_then(|name| name.to_str()),
        Some("tuckvyn")
    );
    assert_eq!(paths.user_dir, root.join("plugins"));
}
