//! Shared helpers for `tuckvyn-plugin` integration tests.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use tuckvyn_plugin::{PluginPaths, PluginRegistry};

/// Path of the test-support mock plugin binary built by Cargo for this crate.
pub const MOCK_BIN: &str = env!("CARGO_BIN_EXE_tuckvyn-plugin-mock");

/// File name the mock binary is copied to inside a plugin directory. The
/// manifest entry is always `mock`; on Windows `resolve_entry` appends `.exe`.
pub fn mock_file_name() -> &'static str {
    if cfg!(windows) { "mock.exe" } else { "mock" }
}

/// A valid manifest for the mock binary under the given plugin id.
pub fn mock_manifest(id: &str, abi: &str) -> String {
    format!(
        r#"id = "{id}"
name = "Mock {id}"
version = "0.1.0"
abi = "{abi}"
kind = "archive"
capabilities = {{ read = true, list = true, extract = true }}
entry = "mock"
description = "test fixture"
"#
    )
}

/// Create `<plugins_root>/<id>/plugin.toml` with `manifest` and copy the
/// mock plugin binary into the directory as `mock` / `mock.exe`.
///
/// The mock's behaviour is derived from the directory name `mock-<mode>`.
pub fn install_plugin(plugins_root: &Path, id: &str, manifest: &str) -> PathBuf {
    let dir = plugins_root.join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("plugin.toml"), manifest).unwrap();
    fs::copy(MOCK_BIN, dir.join(mock_file_name())).unwrap();
    dir
}

/// Install the mock plugin as `mock-<mode>` under `<root>/plugins/` with an
/// ABI-1 manifest. Returns the plugin directory.
pub fn install_mock(root: &Path, mode: &str) -> PathBuf {
    let id = format!("mock-{mode}");
    install_plugin(&root.join("plugins"), &id, &mock_manifest(&id, "1"))
}

/// Load a registry rooted at `root` (`root/plugins`, `root/plugins.json`).
pub fn registry(root: &Path) -> PluginRegistry {
    PluginRegistry::load(PluginPaths::for_root(root)).expect("load plugin registry")
}

/// Process ids recorded by the mock plugin in `pids.log`.
pub fn pids(plugin_dir: &Path) -> Vec<u32> {
    fs::read_to_string(plugin_dir.join("pids.log"))
        .map(|text| {
            text.lines()
                .filter_map(|line| line.trim().parse().ok())
                .collect()
        })
        .unwrap_or_default()
}
