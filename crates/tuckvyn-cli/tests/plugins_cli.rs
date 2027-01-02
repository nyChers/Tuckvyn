//! Integration tests for `tuckvyn plugins list|enable|disable|test`.
//!
//! Each invocation runs the real `tuckvyn` binary with the plugin locations
//! redirected to a temporary directory through the documented environment
//! variables, so the tests never touch the user's real configuration.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

const SAMPLE_ID: &str = "sample-tar-lister";

const EXT_MANIFEST: &str = r#"
id = "sample-ext"
name = "Sample External"
version = "1.2.3"
abi = "1"
kind = "archive"
capabilities = { read = true, list = true, extract = true }
entry = "plugin.bin"
description = "test plugin"
license = "MIT"
"#;

fn tuckvyn(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tuckvyn"))
        .args(args)
        .env("TUCKVYN_PLUGIN_CONFIG_DIR", root)
        .env("TUCKVYN_PLUGINS_DIR", root.join("plugins"))
        .env("TUCKVYN_BUILTIN_PLUGINS_DIRS", root.join("bundled"))
        .output()
        .expect("run tuckvyn")
}

/// The deprecated `TUCKUYN_*` spellings are still accepted: only the legacy
/// variables are set here, and the new ones are explicitly removed so the
/// fallback path is exercised even on a developer machine that exports them.
fn tuckvyn_with_legacy_env(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tuckvyn"))
        .args(args)
        .env_remove("TUCKVYN_PLUGIN_CONFIG_DIR")
        .env_remove("TUCKVYN_PLUGINS_DIR")
        .env_remove("TUCKVYN_BUILTIN_PLUGINS_DIRS")
        .env("TUCKUYN_PLUGIN_CONFIG_DIR", root)
        .env("TUCKUYN_PLUGINS_DIR", root.join("plugins"))
        .env("TUCKUYN_BUILTIN_PLUGINS_DIRS", root.join("bundled"))
        .output()
        .expect("run tuckvyn")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn install_fake_plugin(root: &Path, id: &str, manifest: &str) -> PathBuf {
    let dir = root.join("plugins").join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("plugin.toml"), manifest).unwrap();
    let entry = dir.join(if cfg!(windows) {
        "plugin.bin.exe"
    } else {
        "plugin.bin"
    });
    fs::write(&entry, b"#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&entry, fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir
}

fn json_plugins(output: &Output) -> Vec<Value> {
    let value: Value = serde_json::from_str(&stdout(output)).expect("valid JSON output");
    value["plugins"].as_array().expect("plugins array").clone()
}

fn find<'a>(plugins: &'a [Value], id: &str) -> &'a Value {
    plugins
        .iter()
        .find(|plugin| plugin["id"] == id)
        .unwrap_or_else(|| panic!("plugin {id} not listed"))
}

#[test]
fn plugins_list_enable_disable_and_errors() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir_all(root.join("plugins")).unwrap();
    fs::create_dir_all(root.join("bundled")).unwrap();
    install_fake_plugin(root, "sample-ext", EXT_MANIFEST);

    // list --json: four built-ins first, then the discovered external plugin.
    let output = tuckvyn(root, &["plugins", "list", "--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let plugins = json_plugins(&output);
    let ids: Vec<&str> = plugins.iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(
        ids,
        vec![
            "builtin.zip",
            "builtin.tar",
            "builtin.gz",
            "builtin.7z",
            "sample-ext"
        ]
    );
    for builtin in &plugins[..4] {
        assert_eq!(builtin["enabled"], true, "{builtin}");
        assert_eq!(builtin["abi_ok"], true, "{builtin}");
        assert_eq!(builtin["source"], "builtin", "{builtin}");
        assert_eq!(builtin["kind"], "archive", "{builtin}");
    }
    let ext = find(&plugins, "sample-ext");
    assert_eq!(ext["name"], "Sample External");
    assert_eq!(ext["version"], "1.2.3");
    assert_eq!(ext["kind"], "archive");
    assert_eq!(ext["capabilities"], "read,list,extract");
    assert_eq!(ext["enabled"], false, "external plugins start disabled");
    assert_eq!(ext["abi_ok"], true);
    assert!(
        ext["source"].as_str().unwrap().starts_with("user:"),
        "{ext}"
    );

    // Human-readable table.
    let output = tuckvyn(root, &["plugins", "list"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 6, "{text}");
    assert!(lines[0].starts_with("ID"), "{text}");
    assert!(lines[0].contains("CAPABILITIES"), "{text}");
    assert!(text.contains("builtin.zip"), "{text}");
    assert!(text.contains("sample-ext"), "{text}");
    assert!(
        text.contains("no"),
        "external plugin shows as disabled: {text}"
    );
    assert!(text.contains("user:"), "{text}");

    // enable persists to plugins.json.
    let output = tuckvyn(root, &["plugins", "enable", "sample-ext"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output).trim(), "plugin 'sample-ext' enabled");
    let config_path = root.join("plugins.json");
    assert!(config_path.is_file(), "enable writes plugins.json");
    let config: Value = serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
    assert_eq!(config["version"], 1);
    assert_eq!(config["enabled"]["sample-ext"], true);

    let plugins = json_plugins(&tuckvyn(root, &["plugins", "list", "--json"]));
    assert_eq!(find(&plugins, "sample-ext")["enabled"], true);

    // enable --json
    let output = tuckvyn(root, &["plugins", "enable", "sample-ext", "--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let value: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        value,
        serde_json::json!({ "id": "sample-ext", "enabled": true })
    );

    // disable persists too.
    let output = tuckvyn(root, &["plugins", "disable", "sample-ext"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output).trim(), "plugin 'sample-ext' disabled");
    let config: Value = serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
    assert!(config["enabled"].get("sample-ext").is_none(), "{config}");
    let plugins = json_plugins(&tuckvyn(root, &["plugins", "list", "--json"]));
    assert_eq!(find(&plugins, "sample-ext")["enabled"], false);

    // Built-ins are immutable.
    for args in [
        ["plugins", "enable", "builtin.zip"],
        ["plugins", "disable", "builtin.tar"],
    ] {
        let output = tuckvyn(root, &args);
        assert_eq!(output.status.code(), Some(1), "args {args:?}");
        assert!(
            stderr(&output).contains("E_PLUGIN_BUILTIN"),
            "{}",
            stderr(&output)
        );
    }

    // Unknown ids and disabled external plugins carry stable error codes.
    let output = tuckvyn(root, &["plugins", "enable", "no-such-plugin"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("E_PLUGIN_NOT_FOUND"),
        "{}",
        stderr(&output)
    );

    let output = tuckvyn(root, &["plugins", "test", "no-such-plugin"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("E_PLUGIN_NOT_FOUND"),
        "{}",
        stderr(&output)
    );

    let output = tuckvyn(root, &["plugins", "test", "sample-ext"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("E_PLUGIN_DISABLED"),
        "{}",
        stderr(&output)
    );

    // Built-in test checks format routing and exits 0.
    let output = tuckvyn(root, &["plugins", "test", "builtin.zip", "--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["id"], "builtin.zip");
    assert_eq!(report["ok"], true);
    assert!(
        report["message"].as_str().unwrap().contains("zip"),
        "{report}"
    );

    let output = tuckvyn(root, &["plugins", "test", "builtin.tar"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout(&output).contains("OK"), "{}", stdout(&output));
    assert!(stdout(&output).contains("tar"), "{}", stdout(&output));
}

/// The old `TUCKUYN_*` plugin-location spellings remain accepted as
/// deprecated aliases: with only those variables set, the real CLI still
/// discovers the user plugin and persists `plugins.json` under that root.
#[test]
fn legacy_plugin_env_aliases_still_redirect_the_cli() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir_all(root.join("plugins")).unwrap();
    fs::create_dir_all(root.join("bundled")).unwrap();
    install_fake_plugin(root, "sample-ext", EXT_MANIFEST);

    let output = tuckvyn_with_legacy_env(root, &["plugins", "list", "--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let plugins = json_plugins(&output);
    let ext = find(&plugins, "sample-ext");
    assert_eq!(ext["enabled"], false, "{ext}");
    let source = ext["source"].as_str().unwrap();
    assert!(source.starts_with("user:"), "{ext}");
    assert!(
        source.contains("plugins") && source.contains("sample-ext"),
        "legacy TUCKUYN_PLUGINS_DIR must point discovery at the scratch root: {ext}"
    );

    // TUCKUYN_PLUGIN_CONFIG_DIR is the config root that receives plugins.json.
    let output = tuckvyn_with_legacy_env(root, &["plugins", "enable", "sample-ext"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let config_path = root.join("plugins.json");
    assert!(
        config_path.is_file(),
        "legacy TUCKUYN_PLUGIN_CONFIG_DIR must receive plugins.json"
    );
    let config: Value = serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
    assert_eq!(config["enabled"]["sample-ext"], true);
}

fn sample_bin() -> Option<PathBuf> {
    match std::env::var_os("TUCKUYN_SAMPLE_PLUGIN_BIN") {
        Some(value) if !value.is_empty() => {
            let path = PathBuf::from(value);
            if path.is_file() {
                Some(path)
            } else {
                eprintln!(
                    "SKIP sample plugin CLI test: TUCKUYN_SAMPLE_PLUGIN_BIN points to '{}' which is not a file",
                    path.display()
                );
                None
            }
        }
        _ => {
            eprintln!(
                "SKIP sample plugin CLI test: set TUCKUYN_SAMPLE_PLUGIN_BIN to the built sample-tar-lister executable to run this test"
            );
            None
        }
    }
}

#[test]
fn plugins_test_runs_the_external_sample_plugin() {
    let Some(bin) = sample_bin() else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let plugin_dir = root.join("plugins").join(SAMPLE_ID);
    fs::create_dir_all(&plugin_dir).unwrap();
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins")
        .join(SAMPLE_ID)
        .join("plugin.toml");
    fs::copy(&manifest, plugin_dir.join("plugin.toml")).unwrap();
    fs::copy(
        &bin,
        plugin_dir.join(format!("{SAMPLE_ID}{}", std::env::consts::EXE_SUFFIX)),
    )
    .unwrap();

    // Not enabled yet: the test command refuses without spawning the plugin.
    let output = tuckvyn(root, &["plugins", "test", SAMPLE_ID]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("E_PLUGIN_DISABLED"),
        "{}",
        stderr(&output)
    );

    let output = tuckvyn(root, &["plugins", "enable", SAMPLE_ID]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));

    // Handshake (no archive).
    let output = tuckvyn(root, &["plugins", "test", SAMPLE_ID, "--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["id"], SAMPLE_ID);
    assert_eq!(report["ok"], true);
    assert_eq!(report["message"], "handshake succeeded");

    // Probe a real TAR archive created by the test.
    let tar = root.join("sample.tar");
    fs::write(&tar, minimal_tar()).unwrap();
    let output = tuckvyn(
        root,
        &[
            "plugins",
            "test",
            SAMPLE_ID,
            "--archive",
            tar.to_str().unwrap(),
            "--json",
        ],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["ok"], true);
    assert_eq!(report["message"], "probe succeeded (format: tar)");

    // After disabling, the plugin is no longer run.
    let output = tuckvyn(root, &["plugins", "disable", SAMPLE_ID]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let output = tuckvyn(root, &["plugins", "test", SAMPLE_ID]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("E_PLUGIN_DISABLED"),
        "{}",
        stderr(&output)
    );
}

/// One-file plain TAR archive with a valid header checksum.
fn minimal_tar() -> Vec<u8> {
    let mut header = [0u8; 512];
    header[..8].copy_from_slice(b"hi.txt\0\0");
    header[100..108].copy_from_slice(b"0000644\0");
    header[108..116].copy_from_slice(b"0000000\0");
    header[116..124].copy_from_slice(b"0000000\0");
    header[124..136].copy_from_slice(b"00000000005\0");
    header[136..148].copy_from_slice(b"00000000000\0");
    header[148..156].fill(b' ');
    header[156] = b'0';
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    let sum: u64 = header.iter().map(|&byte| u64::from(byte)).sum();
    let text = format!("{sum:06o}\0 ");
    header[148..156].copy_from_slice(text.as_bytes());

    let mut tar = header.to_vec();
    tar.extend_from_slice(b"hello");
    tar.extend(std::iter::repeat_n(0u8, 512 - 5));
    tar.extend_from_slice(&[0u8; 1024]);
    tar
}
