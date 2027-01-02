//! Discovery, enable/disable persistence, ABI gating and registry behaviour.

mod common;

use std::fs;
use std::path::Path;

use common::{install_mock, install_plugin, mock_manifest, pids, registry};
use tuckvyn_plugin::{PluginError, PluginPaths, PluginRegistry, PluginSource};

fn user_plugin(registry: &PluginRegistry, id: &str) -> tuckvyn_plugin::PluginInfo {
    registry
        .list()
        .into_iter()
        .find(|plugin| plugin.id == id)
        .unwrap_or_else(|| panic!("plugin {id} should be listed"))
}

fn tar_named_file(root: &Path, name: &str) -> std::path::PathBuf {
    let path = root.join(name);
    fs::write(&path, b"not really a tar file").unwrap();
    path
}

#[test]
fn discovers_builtin_and_user_plugins() {
    let temp = tempfile::tempdir().unwrap();
    install_mock(temp.path(), "good");
    let mut registry = registry(temp.path());

    assert!(registry.errors().is_empty(), "{:?}", registry.errors());
    let plugins = registry.list();
    let builtin_ids: Vec<&str> = plugins
        .iter()
        .filter(|plugin| plugin.source == "builtin")
        .map(|plugin| plugin.id.as_str())
        .collect();
    assert_eq!(
        builtin_ids,
        ["builtin.zip", "builtin.tar", "builtin.gz", "builtin.7z"]
    );
    for builtin in plugins.iter().filter(|plugin| plugin.source == "builtin") {
        assert!(
            builtin.enabled,
            "builtin {} must always be enabled",
            builtin.id
        );
        assert!(builtin.abi_ok);
        assert_eq!(builtin.kind, "archive");
        assert!(!builtin.name.is_empty());
        assert!(!builtin.version.is_empty());
        assert!(
            builtin.capabilities.split(',').any(|cap| cap == "read"),
            "{}",
            builtin.capabilities
        );
    }
    // Built-ins come first; external plugins follow sorted by id.
    assert_eq!(plugins[0].source, "builtin");
    assert_eq!(plugins.len(), 5);

    let mock = user_plugin(&registry, "mock-good");
    assert_eq!(mock.name, "Mock mock-good");
    assert_eq!(mock.version, "0.1.0");
    assert_eq!(mock.kind, "archive");
    assert_eq!(mock.capabilities, "read,list,extract");
    // External plugins are discovered but disabled by default.
    assert!(!mock.enabled);
    assert!(mock.abi_ok);
    assert!(mock.source.starts_with("user:"), "{}", mock.source);
    assert_eq!(
        mock.source,
        format!(
            "user:{}",
            temp.path().join("plugins").join("mock-good").display()
        )
    );

    assert!(!registry.is_enabled("mock-good"));
    assert!(registry.is_enabled("builtin.tar"));
    assert!(!registry.is_enabled("does-not-exist"));
    assert!(registry.external("mock-good").is_some());
    assert!(registry.external("builtin.tar").is_none());

    // Enabling is explicit and reflected in the listing.
    registry.set_enabled("mock-good", true).unwrap();
    assert!(registry.is_enabled("mock-good"));
    let mock = user_plugin(&registry, "mock-good");
    assert!(mock.enabled);
    assert!(registry.external("mock-good").is_some());
}

#[test]
fn invalid_manifests_are_reported_and_not_loaded() {
    let temp = tempfile::tempdir().unwrap();
    let plugins_root = temp.path().join("plugins");

    let broken = plugins_root.join("broken");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join("plugin.toml"), "id = \"broken\"\nname = ").unwrap();

    let missing_manifest = plugins_root.join("no-manifest");
    fs::create_dir_all(&missing_manifest).unwrap();

    install_plugin(&plugins_root, "bad-id", &mock_manifest("Bad_Id", "1"));

    let registry = registry(temp.path());
    let ids: Vec<String> = registry
        .list()
        .into_iter()
        .map(|plugin| plugin.id)
        .collect();
    assert!(
        ids.iter()
            .all(|id| !id.starts_with("broken") && id != "Bad_Id" && id != "bad-id")
    );
    assert_eq!(ids.len(), 4, "only the built-ins should load: {ids:?}");

    let errors = registry.errors();
    assert_eq!(errors.len(), 3, "{errors:?}");
    let broken_error = errors
        .iter()
        .find(|error| error.to_string().contains("broken"))
        .expect("broken manifest error");
    assert_eq!(broken_error.code(), "E_PLUGIN_MANIFEST");
    assert!(
        broken_error
            .to_string()
            .contains(&broken.join("plugin.toml").display().to_string()),
        "{broken_error}"
    );

    let missing_error = errors
        .iter()
        .find(|error| error.to_string().contains("no-manifest"))
        .expect("missing manifest error");
    assert_eq!(missing_error.code(), "E_PLUGIN_MANIFEST");
    assert!(
        missing_error.to_string().contains("plugin.toml not found"),
        "{missing_error}"
    );

    let bad_id_error = errors
        .iter()
        .find(|error| error.to_string().contains("bad-id"))
        .expect("bad id error");
    assert_eq!(bad_id_error.code(), "E_PLUGIN_MANIFEST");

    assert!(registry.external("bad-id").is_none());
}

#[test]
fn manifest_id_must_match_its_directory_name() {
    let temp = tempfile::tempdir().unwrap();
    install_plugin(
        &temp.path().join("plugins"),
        "dir-name",
        &mock_manifest("other-id", "1"),
    );

    let registry = registry(temp.path());
    assert!(registry.external("other-id").is_none());
    assert!(registry.external("dir-name").is_none());
    assert_eq!(registry.errors().len(), 1, "{:?}", registry.errors());
    let error = &registry.errors()[0];
    assert_eq!(error.code(), "E_PLUGIN_MANIFEST");
    assert!(
        error.to_string().contains("does not match manifest id"),
        "{error}"
    );
    assert!(error.to_string().contains("dir-name"), "{error}");
}

#[test]
fn user_directory_wins_over_bundled_directories_and_duplicates_are_reported() {
    let temp = tempfile::tempdir().unwrap();
    install_mock(temp.path(), "good");
    let bundled = temp.path().join("bundled");
    install_plugin(&bundled, "mock-good", &mock_manifest("mock-good", "1"));
    install_plugin(
        &bundled,
        "bundled-only",
        &mock_manifest("bundled-only", "1"),
    );

    let paths = PluginPaths {
        config_file: temp.path().join("plugins.json"),
        user_dir: temp.path().join("plugins"),
        builtin_dirs: vec![bundled.clone(), temp.path().join("missing-bundled-dir")],
    };
    let registry = PluginRegistry::load(paths).unwrap();

    let mock = user_plugin(&registry, "mock-good");
    assert!(mock.source.starts_with("user:"), "{}", mock.source);

    let only = user_plugin(&registry, "bundled-only");
    assert_eq!(
        only.source,
        format!("bundled:{}", bundled.join("bundled-only").display())
    );

    let errors = registry.errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code(), "E_PLUGIN_MANIFEST");
    assert!(
        errors[0]
            .to_string()
            .contains("duplicate plugin id 'mock-good'"),
        "{errors:?}"
    );

    // Source label helpers.
    assert_eq!(PluginSource::Builtin.label(), "builtin");
    assert_eq!(PluginSource::User(Path::new("x").into()).label(), "user:x");
    assert_eq!(
        PluginSource::Bundled(Path::new("x").into()).label(),
        "bundled:x"
    );
}

#[test]
fn disabling_persists_and_prevents_the_plugin_from_being_loaded() {
    let temp = tempfile::tempdir().unwrap();
    let plugin_dir = install_mock(temp.path(), "good");
    let mut reg = registry(temp.path());
    let archive = tar_named_file(temp.path(), "sample.tar");

    // Disabled by default: test() refuses before spawning anything.
    let error = reg
        .test("mock-good", Some(&archive))
        .expect_err("disabled by default");
    assert_eq!(error.code(), "E_PLUGIN_DISABLED", "{error}");
    assert!(
        pids(&plugin_dir).is_empty(),
        "disabled plugin must not be spawned"
    );

    // After explicit enablement test() runs the external process and probes it.
    reg.set_enabled("mock-good", true).unwrap();
    let report = reg.test("mock-good", Some(&archive)).unwrap();
    assert!(report.ok, "{}", report.message);
    assert!(
        report.message.contains("probe succeeded"),
        "{}",
        report.message
    );
    assert!(report.message.contains("tar"), "{}", report.message);
    assert_eq!(pids(&plugin_dir).len(), 1, "one probe invocation expected");

    reg.set_enabled("mock-good", false).unwrap();
    assert!(!reg.is_enabled("mock-good"));
    assert!(
        reg.external("mock-good").is_some(),
        "disabled plugins stay discovered"
    );
    assert!(!user_plugin(&reg, "mock-good").enabled);

    // Disabled: test() refuses before spawning anything.
    let error = reg
        .test("mock-good", None)
        .expect_err("disabled plugin must not run");
    assert_eq!(error.code(), "E_PLUGIN_DISABLED", "{error}");
    assert!(matches!(error, PluginError::Disabled(ref id) if id == "mock-good"));
    assert_eq!(
        pids(&plugin_dir).len(),
        1,
        "disabled plugin must not be spawned"
    );
    let disabled_report = reg
        .test("mock-good", Some(&archive))
        .expect_err("still disabled");
    assert_eq!(disabled_report.code(), "E_PLUGIN_DISABLED");

    // The configuration file records no enabled flag for the plugin.
    let config_path = temp.path().join("plugins.json");
    let config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
    assert_eq!(config["version"], 1);
    assert!(config["enabled"].get("mock-good").is_none(), "{config}");

    // A fresh registry sees the persisted disabled state.
    let mut reloaded = registry(temp.path());
    assert!(!reloaded.is_enabled("mock-good"));
    assert!(reloaded.external("mock-good").is_some());
    assert!(!user_plugin(&reloaded, "mock-good").enabled);
    assert_eq!(pids(&plugin_dir).len(), 1);

    // Re-enabling persists again and the plugin can run.
    reloaded.set_enabled("mock-good", true).unwrap();
    let config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
    assert_eq!(config["enabled"]["mock-good"], true);

    let reloaded_again = registry(temp.path());
    assert!(reloaded_again.is_enabled("mock-good"));
    assert!(reloaded_again.external("mock-good").is_some());
    let report = reloaded_again.test("mock-good", None).unwrap();
    assert!(report.ok, "{}", report.message);
    assert!(
        report.message.contains("handshake succeeded"),
        "{}",
        report.message
    );
    assert_eq!(
        pids(&plugin_dir).len(),
        2,
        "re-enabled plugin should run again"
    );
}

#[test]
fn abi_mismatch_is_listed_but_not_loaded() {
    let temp = tempfile::tempdir().unwrap();
    let plugin_dir = install_plugin(
        &temp.path().join("plugins"),
        "future",
        &mock_manifest("future", "2"),
    );
    let mut reg = registry(temp.path());

    let info = user_plugin(&reg, "future");
    assert!(
        !info.abi_ok,
        "ABI 2 must not be reported as compatible with host ABI 1"
    );
    assert!(
        !info.enabled,
        "incompatible plugins are disabled by default"
    );
    assert!(
        reg.external("future").is_some(),
        "incompatible plugins stay listed"
    );
    assert!(
        reg.errors().is_empty(),
        "an ABI mismatch is not a manifest error: {:?}",
        reg.errors()
    );

    let error = reg
        .set_enabled("future", true)
        .expect_err("cannot enable ABI 2 plugin");
    assert_eq!(error.code(), "E_PLUGIN_ABI", "{error}");
    match &error {
        PluginError::AbiMismatch {
            id,
            found,
            required,
        } => {
            assert_eq!(id.as_str(), "future");
            assert_eq!(*found, "2");
            assert_eq!(*required, "1");
        }
        other => panic!("unexpected error: {other}"),
    }
    assert!(error.to_string().contains("future") && error.to_string().contains('2'));
    assert!(!reg.is_enabled("future"));

    let error = reg
        .test("future", None)
        .expect_err("cannot test ABI 2 plugin");
    assert_eq!(error.code(), "E_PLUGIN_ABI");
    assert!(
        pids(&plugin_dir).is_empty(),
        "incompatible plugin must never be spawned"
    );

    // Disabling an incompatible plugin is a no-op that succeeds.
    reg.set_enabled("future", false).unwrap();
    assert!(!reg.is_enabled("future"));
}

#[test]
fn builtin_plugins_are_always_enabled_and_immutable() {
    let temp = tempfile::tempdir().unwrap();
    let mut reg = registry(temp.path());

    let error = reg
        .set_enabled("builtin.zip", false)
        .expect_err("builtins cannot be disabled");
    assert_eq!(error.code(), "E_PLUGIN_BUILTIN", "{error}");
    assert!(matches!(error, PluginError::BuiltinImmutable(ref id) if id == "builtin.zip"));
    assert!(reg.is_enabled("builtin.zip"));
    assert!(user_plugin(&reg, "builtin.zip").enabled);

    // Enabling a built-in is rejected too: built-in entries are immutable.
    let error = reg
        .set_enabled("builtin.tar", true)
        .expect_err("builtins cannot be changed");
    assert_eq!(error.code(), "E_PLUGIN_BUILTIN", "{error}");
    assert!(reg.is_enabled("builtin.tar"));
    assert!(
        !temp.path().join("plugins.json").exists(),
        "builtin toggles must not write config"
    );
}

#[test]
fn unknown_plugins_are_not_found() {
    let temp = tempfile::tempdir().unwrap();
    let mut reg = registry(temp.path());

    for enabled in [true, false] {
        let error = reg
            .set_enabled("no-such-plugin", enabled)
            .expect_err("unknown plugin");
        assert_eq!(error.code(), "E_PLUGIN_NOT_FOUND", "{error}");
        assert!(matches!(error, PluginError::NotFound(ref id) if id == "no-such-plugin"));
    }
    let error = reg
        .test("no-such-plugin", None)
        .expect_err("unknown plugin");
    assert_eq!(error.code(), "E_PLUGIN_NOT_FOUND");
}

#[test]
fn malformed_or_future_configuration_is_reported() {
    let temp = tempfile::tempdir().unwrap();
    let config_path = temp.path().join("plugins.json");

    fs::write(&config_path, "this is not json").unwrap();
    let error = PluginRegistry::load(PluginPaths::for_root(temp.path()))
        .err()
        .expect("malformed config");
    assert_eq!(error.code(), "E_PLUGIN_CONFIG", "{error}");
    assert!(error.to_string().contains("plugins.json"), "{error}");

    fs::write(&config_path, r#"{"version": 2, "enabled": {}}"#).unwrap();
    let error = PluginRegistry::load(PluginPaths::for_root(temp.path()))
        .err()
        .expect("future config version");
    assert_eq!(error.code(), "E_PLUGIN_CONFIG", "{error}");
    assert!(error.to_string().contains("version"), "{error}");

    fs::write(
        &config_path,
        r#"{"version": 1, "enabled": {"some-plugin": true}}"#,
    )
    .unwrap();
    let registry = PluginRegistry::load(PluginPaths::for_root(temp.path())).expect("valid config");
    // Config entries for unknown plugins are ignored: only discovered,
    // ABI-compatible plugins can be enabled.
    assert!(!registry.is_enabled("some-plugin"));
    assert!(registry.external("some-plugin").is_none());
}

#[test]
fn builtin_plugin_test_reports_formats_and_archive_routing() {
    let temp = tempfile::tempdir().unwrap();
    let registry = registry(temp.path());

    let report = registry.test("builtin.zip", None).unwrap();
    assert!(report.ok, "{}", report.message);
    assert!(
        report.message.contains("built-in plugin handles:"),
        "{}",
        report.message
    );
    assert!(report.message.contains("zip"), "{}", report.message);

    // A plain text file is not recognised by any built-in format.
    let text = temp.path().join("notes.bin");
    fs::write(&text, b"just some plain text, no archive magic here").unwrap();
    let report = registry.test("builtin.zip", Some(&text)).unwrap();
    assert!(!report.ok, "{}", report.message);
    assert!(
        report.message.contains("no built-in format recognised"),
        "{}",
        report.message
    );

    // A real zip signature is detected as zip and routed to builtin.zip.
    let fake_zip = temp.path().join("fake.zip");
    fs::write(&fake_zip, [b"PK\x03\x04".as_slice(), &[0u8; 64]].concat()).unwrap();
    let report = registry.test("builtin.zip", Some(&fake_zip)).unwrap();
    assert!(report.ok, "{}", report.message);
    assert!(
        report.message.contains("archive detected as zip"),
        "{}",
        report.message
    );
    assert!(
        report.message.contains("routed to builtin.zip"),
        "{}",
        report.message
    );

    // ... and a zip is *not* routed to the TAR plugin.
    let report = registry.test("builtin.tar", Some(&fake_zip)).unwrap();
    assert!(!report.ok, "{}", report.message);
    assert!(
        report.message.contains("not builtin.tar"),
        "{}",
        report.message
    );

    // Missing archives surface as an I/O error.
    let missing = temp.path().join("missing.tar");
    let error = registry
        .test("builtin.tar", Some(&missing))
        .expect_err("missing archive");
    assert_eq!(error.code(), "E_PLUGIN_IO", "{error}");

    let error = registry
        .test("builtin.nope", None)
        .expect_err("unknown builtin");
    assert_eq!(error.code(), "E_PLUGIN_NOT_FOUND");
}
