//! Contract tests for the application-layer plugin facade:
//! `plugins()`, `set_plugin_enabled(id, bool)`, `test_plugin(...)`,
//! `PluginInfo` and `PluginError::code()`.
//!
//! Environment variables are process-global, so every test that touches them
//! holds `ENV_LOCK` and points the plugin system at its own temporary root.

use std::fs;
use std::path::Path;
use std::sync::Mutex;

use tuckvyn_app::{
    ArchiveService, CancelToken, CreateRequest, PluginError, PluginInfo, plugins,
    set_plugin_enabled, test_plugin,
};
use tuckvyn_core::FormatId;

static ENV_LOCK: Mutex<()> = Mutex::new(());

/// Points the plugin system at `root` for as long as it is alive and restores
/// the previous environment afterwards.
struct PluginEnv {
    root: std::path::PathBuf,
    saved: Vec<(&'static str, Option<String>)>,
    _guard: std::sync::MutexGuard<'static, ()>,
}

impl PluginEnv {
    fn new() -> Self {
        let guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let root = std::env::temp_dir().join(format!(
            "tuckvyn-app-plugin-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("plugins")).unwrap();
        let bundled = root.join("bundled");
        fs::create_dir_all(&bundled).unwrap();
        let vars = [
            ("TUCKUYN_PLUGIN_CONFIG_DIR", root.clone()),
            ("TUCKUYN_PLUGINS_DIR", root.join("plugins")),
            ("TUCKUYN_BUILTIN_PLUGINS_DIRS", bundled),
        ];
        let mut saved = Vec::new();
        for (name, value) in vars {
            saved.push((name, std::env::var(name).ok()));
            // SAFETY: every test in this file holds `ENV_LOCK`.
            unsafe { std::env::set_var(name, value) };
        }
        Self {
            root,
            saved,
            _guard: guard,
        }
    }

    fn root(&self) -> &Path {
        &self.root
    }

    fn config_file(&self) -> std::path::PathBuf {
        self.root.join("plugins.json")
    }

    fn user_dir(&self) -> std::path::PathBuf {
        self.root.join("plugins")
    }
}

impl Drop for PluginEnv {
    fn drop(&mut self) {
        for (name, value) in &self.saved {
            // SAFETY: every test in this file holds `ENV_LOCK`.
            unsafe {
                match value {
                    Some(value) => std::env::set_var(name, value),
                    None => std::env::remove_var(name),
                }
            }
        }
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Write a plugin directory with the given manifest body and a dummy entry
/// file. Returns the plugin directory.
fn write_plugin(user_dir: &Path, id: &str, manifest_body: &str, entry: &str) -> std::path::PathBuf {
    let dir = user_dir.join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("plugin.toml"), manifest_body).unwrap();
    let entry_path = dir.join(entry);
    if let Some(parent) = entry_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&entry_path, b"#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&entry_path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir
}

const ALPHA_MANIFEST: &str = r#"
id = "ext-alpha"
name = "External Alpha"
version = "1.2.3"
abi = "1"
kind = "archive"
capabilities = { read = true, list = true, extract = true }
entry = "plugin.bin"
description = "test plugin"
homepage = "https://example.invalid/alpha"
license = "MIT"
"#;

const BAD_ABI_MANIFEST: &str = r#"
id = "ext-badabi"
name = "Future ABI Plugin"
version = "0.1.0"
abi = "2"
kind = "archive"
capabilities = { read = true, list = true }
entry = "plugin.bin"
"#;

fn find<'a>(infos: &'a [PluginInfo], id: &str) -> &'a PluginInfo {
    infos
        .iter()
        .find(|info| info.id == id)
        .unwrap_or_else(|| panic!("plugin {id} not listed"))
}

#[test]
fn builtin_entries_are_always_enabled_and_cannot_be_disabled() {
    let env = PluginEnv::new();
    let infos = plugins().expect("plugins() succeeds");
    let ids: Vec<&str> = infos.iter().map(|info| info.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["builtin.zip", "builtin.tar", "builtin.gz", "builtin.7z"],
        "exactly the four built-in entries in fixed order"
    );
    for info in &infos {
        assert_eq!(info.kind, "archive", "{}", info.id);
        assert_eq!(info.source, "builtin", "{}", info.id);
        assert!(info.enabled, "{} must be enabled", info.id);
        assert!(info.abi_ok, "{} must be abi_ok", info.id);
        assert!(!info.name.is_empty() && !info.version.is_empty());
        assert!(info.capabilities.contains("read"), "{}", info.id);
    }

    let error = set_plugin_enabled("builtin.zip", false).expect_err("built-ins are immutable");
    assert_eq!(error.code(), "E_PLUGIN_BUILTIN");
    let error = set_plugin_enabled("builtin.tar", true).expect_err("built-ins are immutable");
    assert_eq!(error.code(), "E_PLUGIN_BUILTIN");
    assert!(
        !env.config_file().exists(),
        "no config written for built-ins"
    );
    assert!(plugins().unwrap().iter().all(|info| info.enabled));
}

#[test]
fn external_plugins_default_disabled_and_enablement_persists() {
    let env = PluginEnv::new();
    write_plugin(&env.user_dir(), "ext-alpha", ALPHA_MANIFEST, "plugin.bin");
    write_plugin(
        &env.user_dir(),
        "ext-badabi",
        BAD_ABI_MANIFEST,
        "plugin.bin",
    );
    // Invalid manifests are skipped, never listed and never fatal.
    write_plugin(
        &env.user_dir(),
        "ext-broken",
        "id = \"ext-broken\"\nname = \"Broken\"\n",
        "plugin.bin",
    );
    write_plugin(
        &env.user_dir(),
        "ext-escape",
        &ALPHA_MANIFEST
            .replace("ext-alpha", "ext-escape")
            .replace("plugin.bin", "../outside.exe"),
        "plugin.bin",
    );

    let infos = plugins().expect("plugins() succeeds despite broken plugin dirs");
    let ids: Vec<&str> = infos.iter().map(|info| info.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "builtin.zip",
            "builtin.tar",
            "builtin.gz",
            "builtin.7z",
            "ext-alpha",
            "ext-badabi"
        ],
        "built-ins first, then valid external plugins sorted by id"
    );

    let alpha = find(&infos, "ext-alpha");
    assert_eq!(alpha.name, "External Alpha");
    assert_eq!(alpha.version, "1.2.3");
    assert_eq!(alpha.kind, "archive");
    assert_eq!(alpha.capabilities, "read,list,extract");
    assert!(!alpha.enabled, "external plugins are disabled by default");
    assert!(alpha.abi_ok);
    assert!(
        alpha.source.starts_with("user:"),
        "source should identify the user plugin dir, got {}",
        alpha.source
    );
    assert!(alpha.source.contains("ext-alpha"), "{}", alpha.source);

    let badabi = find(&infos, "ext-badabi");
    assert!(!badabi.enabled);
    assert!(!badabi.abi_ok, "ABI mismatch is reported, not thrown");
    assert_eq!(badabi.capabilities, "read,list");
    assert!(!env.config_file().exists(), "listing never writes config");

    // Enable and persist.
    set_plugin_enabled("ext-alpha", true).expect("enable external plugin");
    assert!(env.config_file().exists(), "enable persists plugins.json");
    let text = fs::read_to_string(env.config_file()).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["version"], 1);
    assert_eq!(json["enabled"]["ext-alpha"], true);
    assert!(json["enabled"].get("ext-badabi").is_none());
    let infos = plugins().unwrap();
    assert!(find(&infos, "ext-alpha").enabled);
    assert!(!find(&infos, "ext-badabi").enabled);

    // Disable and persist.
    set_plugin_enabled("ext-alpha", false).expect("disable external plugin");
    let text = fs::read_to_string(env.config_file()).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(json["enabled"].get("ext-alpha").is_none());
    assert!(!find(&plugins().unwrap(), "ext-alpha").enabled);

    // Unknown and skipped ids.
    assert_eq!(
        set_plugin_enabled("no-such-plugin", true)
            .unwrap_err()
            .code(),
        "E_PLUGIN_NOT_FOUND"
    );
    assert_eq!(
        set_plugin_enabled("ext-broken", true).unwrap_err().code(),
        "E_PLUGIN_NOT_FOUND"
    );
    assert_eq!(
        set_plugin_enabled("ext-escape", true).unwrap_err().code(),
        "E_PLUGIN_NOT_FOUND"
    );
    assert!(
        !fs::read_to_string(env.config_file())
            .unwrap()
            .contains("ext-broken")
    );
}

#[test]
fn abi_mismatch_stays_disabled_and_cannot_be_enabled() {
    let env = PluginEnv::new();
    write_plugin(
        &env.user_dir(),
        "ext-badabi",
        BAD_ABI_MANIFEST,
        "plugin.bin",
    );

    let infos = plugins().expect("ABI mismatch does not fail discovery");
    let badabi = find(&infos, "ext-badabi");
    assert!(!badabi.abi_ok);
    assert!(!badabi.enabled);

    let error = set_plugin_enabled("ext-badabi", true).expect_err("ABI mismatch must be rejected");
    assert_eq!(error.code(), "E_PLUGIN_ABI");
    assert!(error.to_string().contains("ext-badabi"), "{error}");
    assert!(
        !env.config_file().exists(),
        "rejected enable must not write config"
    );
    assert!(!find(&plugins().unwrap(), "ext-badabi").enabled);

    // Disabling an incompatible plugin is a harmless no-op.
    set_plugin_enabled("ext-badabi", false).expect("disable is allowed");
}

#[test]
fn malformed_config_is_reported_with_stable_code() {
    let env = PluginEnv::new();
    fs::write(env.config_file(), b"{ not json").unwrap();
    let error = plugins().expect_err("malformed config is an error");
    assert_eq!(error.code(), "E_PLUGIN_CONFIG");
    assert!(error.to_string().contains("plugins.json"), "{error}");

    fs::write(env.config_file(), br#"{"version": 99, "enabled": {}}"#).unwrap();
    assert_eq!(plugins().unwrap_err().code(), "E_PLUGIN_CONFIG");
}

#[test]
fn builtin_test_checks_format_routing_without_changing_behavior() {
    let env = PluginEnv::new();
    let _ = &env;

    let report = test_plugin("builtin.zip", None).expect("builtin zip test");
    assert!(report.ok, "{report:?}");
    assert_eq!(report.id, "builtin.zip");
    assert!(report.message.contains("zip"), "{}", report.message);

    let report = test_plugin("builtin.tar", None).unwrap();
    assert!(report.ok);
    assert!(report.message.contains("tar"), "{}", report.message);
    let report = test_plugin("builtin.gz", None).unwrap();
    assert!(report.ok);
    let report = test_plugin("builtin.7z", None).unwrap();
    assert!(report.ok);

    // Create a real ZIP through the normal archive service, then route it.
    let work = env.root().join("work");
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("hello.txt"), b"hello plugins").unwrap();
    let archive = env.root().join("sample.zip");
    let request = CreateRequest::new(vec![work.join("hello.txt")], &archive, FormatId::Zip);
    ArchiveService::new()
        .create_archive(&request, &CancelToken::new(), &mut |_| {})
        .expect("create sample zip");
    assert!(archive.is_file());

    let report = test_plugin("builtin.zip", Some(&archive)).expect("route zip");
    assert!(report.ok, "{report:?}");
    assert!(report.message.contains("zip"), "{}", report.message);
    assert!(report.message.contains("builtin.zip"), "{}", report.message);

    let report = test_plugin("builtin.tar", Some(&archive)).expect("route zip to tar entry");
    assert!(!report.ok, "a ZIP must not route to the TAR built-in entry");
    assert!(report.message.contains("builtin.zip"), "{}", report.message);

    // A file that is not an archive at all.
    let text_file = env.root().join("notes.txt");
    fs::write(
        &text_file,
        b"just some plain text, definitely not an archive",
    )
    .unwrap();
    let report = test_plugin("builtin.zip", Some(&text_file)).expect("probe plain file");
    assert!(!report.ok, "plain text must not be recognised: {report:?}");

    let error = test_plugin("no-such-plugin", None).expect_err("unknown id");
    assert_eq!(error.code(), "E_PLUGIN_NOT_FOUND");
}

#[test]
fn plugin_error_exposes_stable_codes() {
    // Compile-time contract: PluginError is Display + Error + Debug and has
    // `code() -> &'static str`; PluginInfo is Clone + Debug.
    fn assert_traits<T: std::fmt::Display + std::error::Error + std::fmt::Debug>() {}
    assert_traits::<PluginError>();
    let info = find(&plugins().unwrap(), "builtin.zip").clone();
    let copy: PluginInfo = info.clone();
    assert_eq!(format!("{copy:?}"), format!("{info:?}"));

    let cases: [(PluginError, &str); 6] = [
        (PluginError::NotFound("x".into()), "E_PLUGIN_NOT_FOUND"),
        (PluginError::Disabled("x".into()), "E_PLUGIN_DISABLED"),
        (
            PluginError::BuiltinImmutable("builtin.zip".into()),
            "E_PLUGIN_BUILTIN",
        ),
        (PluginError::UnsafePath("..".into()), "E_PLUGIN_PATH"),
        (
            PluginError::AbiMismatch {
                id: "x".into(),
                found: "2".into(),
                required: "1",
            },
            "E_PLUGIN_ABI",
        ),
        (
            PluginError::Protocol {
                id: "x".into(),
                message: "bad".into(),
            },
            "E_PLUGIN_PROTOCOL",
        ),
    ];
    for (error, code) in cases {
        assert_eq!(error.code(), code);
        assert!(!error.to_string().is_empty());
    }
}
