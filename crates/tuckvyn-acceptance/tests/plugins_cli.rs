//! Acceptance tests for the v0.2 `tuckvyn plugins list|enable|disable|test`
//! subcommand (task-33).
//!
//! These tests drive the real CLI binary located through
//! [`common::cli_bin`] (or `TUCKVYN_CLI_BIN`, which the acceptance script sets
//! to the CLI built for the variant under test). Every invocation redirects
//! the plugin locations (`TUCKUYN_PLUGIN_CONFIG_DIR`, `TUCKUYN_PLUGINS_DIR`,
//! `TUCKUYN_BUILTIN_PLUGINS_DIRS`) to a throw-away directory so the user's
//! real plugin configuration is never read or written.
//!
//! Covered here:
//!
//! - `plugins list --json` / text: exact JSON shape, the four built-in
//!   entries first, discovered external plugins sorted by id, `user:` and
//!   `bundled:` sources, ABI mismatches reported as `abi_ok = false` and
//!   disabled, broken plugin directories skipped without failing the list;
//! - `plugins enable|disable`: persisted `plugins.json` shape, text and JSON
//!   confirmations, `E_PLUGIN_BUILTIN` / `E_PLUGIN_NOT_FOUND` /
//!   `E_PLUGIN_ABI` errors, malformed / wrong-version configuration reported
//!   as `E_PLUGIN_CONFIG`;
//! - `plugins test`: built-in routing (OK exit 0, wrong route exit 3 with
//!   `ok: false`, JSON shape `{id, ok, message}`), unknown ids
//!   (`E_PLUGIN_NOT_FOUND`), disabled plugins (`E_PLUGIN_DISABLED`), ABI
//!   mismatches (`E_PLUGIN_ABI`);
//! - hostile plugin manifests (entry traversal, absolute entry, id/directory
//!   mismatch, unparsable TOML) never make a plugin discoverable, and an
//!   enabled plugin that is not a protocol peer fails with `E_PLUGIN_CRASHED`
//!   without leaking its stdout into the CLI's JSON output.
//!
//! No new dependencies are introduced: the binary is located through the
//! existing `common` module and `tempfile`/`serde_json` are already dev
//! dependencies of this crate.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use common::{CliOutput, cli, expected_cli_mode};
use serde_json::{Value, json};

const EXT_ID: &str = "sample-ext";
const BUNDLED_ID: &str = "bundled-ext";
const ABI_OLD_ID: &str = "abi-old";
const CRASH_ID: &str = "crash-ext";

const EXT_MANIFEST: &str = r#"
id = "sample-ext"
name = "Sample External"
version = "1.2.3"
abi = "1"
kind = "archive"
capabilities = { read = true, list = true, extract = true }
entry = "plugin.bin"
description = "acceptance test plugin"
license = "MIT"
"#;

const BUNDLED_MANIFEST: &str = r#"
id = "bundled-ext"
name = "Bundled External"
version = "0.9.0"
abi = "1"
kind = "codec"
capabilities = { read = true }
entry = "plugin.bin"
"#;

const ABI_OLD_MANIFEST: &str = r#"
id = "abi-old"
name = "ABI Mismatch"
version = "1.0.0"
abi = "999"
kind = "archive"
capabilities = { read = true, list = true }
entry = "plugin.bin"
"#;

const CRASH_MANIFEST: &str = r#"
id = "crash-ext"
name = "Not A Protocol Peer"
version = "0.0.1"
abi = "1"
kind = "archive"
capabilities = { read = true, list = true }
entry = "plugin.bin"
"#;

const BUILTIN_IDS: [&str; 4] = ["builtin.zip", "builtin.tar", "builtin.gz", "builtin.7z"];

/// Run the CLI with all three plugin-location variables pointed at `root`.
fn plugins_cli(root: &Path, args: &[&str]) -> CliOutput {
    let mut cmd = cli(args);
    cmd.env("TUCKUYN_PLUGIN_CONFIG_DIR", root)
        .env("TUCKUYN_PLUGINS_DIR", root.join("plugins"))
        .env("TUCKUYN_BUILTIN_PLUGINS_DIRS", root.join("bundled"))
        .stdin(Stdio::null());
    let out = cmd.output().expect("run tuckvyn CLI");
    CliOutput {
        status: out.status.code(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn expect_ok(out: &CliOutput, ctx: &str) {
    assert_eq!(
        out.status,
        Some(0),
        "[{ctx}] expected exit 0:\n{}",
        out.describe()
    );
}

/// Assert a stable `E_PLUGIN_*` failure: exit 1, empty stdout (errors never
/// pollute machine-readable output) and the `error [CODE]` marker on stderr.
fn expect_error(out: &CliOutput, code: &str, ctx: &str) {
    assert_eq!(
        out.status,
        Some(1),
        "[{ctx}] expected exit 1:\n{}",
        out.describe()
    );
    assert!(
        out.stdout.trim().is_empty(),
        "[{ctx}] a failing command must not print to stdout:\n{}",
        out.describe()
    );
    let marker = format!("error [{code}]");
    assert!(
        out.stderr.contains(&marker),
        "[{ctx}] stderr should carry {marker:?}:\n{}",
        out.describe()
    );
}

fn parse_json(out: &CliOutput, ctx: &str) -> Value {
    serde_json::from_str(out.stdout.trim()).unwrap_or_else(|e| {
        panic!(
            "[{ctx}] stdout is not valid JSON ({e}):\n{}",
            out.describe()
        )
    })
}

fn sorted_keys(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .unwrap_or_else(|| panic!("expected a JSON object, got {value}"))
        .keys()
        .cloned()
        .collect();
    keys.sort();
    keys
}

fn entry_name() -> &'static str {
    if cfg!(windows) {
        "plugin.bin.exe"
    } else {
        "plugin.bin"
    }
}

fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod fake plugin");
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

/// Create a syntactically valid plugin directory under `plugins_root/<id>`
/// with a placeholder entry file (never executed by list/enable/disable).
fn install_plugin(plugins_root: &Path, id: &str, manifest: &str) -> PathBuf {
    let dir = plugins_root.join(id);
    fs::create_dir_all(&dir).expect("create plugin dir");
    fs::write(dir.join("plugin.toml"), manifest).expect("write plugin.toml");
    let entry = dir.join(entry_name());
    fs::write(&entry, b"#!/bin/sh\nexit 0\n").expect("write placeholder entry");
    make_executable(&entry);
    dir
}

/// Create a plugin directory in an explicit manifest directory (used for the
/// `bundled:` source) whose id must equal the directory name.
fn install_plugin_in(plugins_root: &Path, id: &str, manifest: &str) -> PathBuf {
    install_plugin(plugins_root, id, manifest)
}

fn plugin_ids(value: &Value) -> Vec<String> {
    value["plugins"]
        .as_array()
        .unwrap_or_else(|| panic!("missing plugins array: {value}"))
        .iter()
        .map(|plugin| {
            plugin["id"]
                .as_str()
                .unwrap_or_else(|| panic!("plugin without string id: {plugin}"))
                .to_owned()
        })
        .collect()
}

fn find_plugin<'a>(value: &'a Value, id: &str) -> &'a Value {
    value["plugins"]
        .as_array()
        .unwrap_or_else(|| panic!("missing plugins array: {value}"))
        .iter()
        .find(|plugin| plugin["id"] == id)
        .unwrap_or_else(|| panic!("plugin {id} not listed: {value}"))
}

fn config_path(root: &Path) -> PathBuf {
    root.join("plugins.json")
}

fn read_config_bytes(root: &Path) -> Vec<u8> {
    fs::read(config_path(root)).unwrap_or_else(|e| {
        panic!(
            "plugins.json at {} is not readable: {e}",
            config_path(root).display()
        )
    })
}

// ---------------------------------------------------------------------------
// list: JSON shape, ordering, sources, ABI flag, broken directories skipped
// ---------------------------------------------------------------------------

#[test]
fn plugins_list_reports_builtins_and_discovered_externals_in_json_and_text() {
    let td = tempfile::tempdir().expect("tempdir");
    let root = td.path();
    fs::create_dir_all(root.join("plugins")).expect("plugins dir");
    fs::create_dir_all(root.join("bundled")).expect("bundled dir");

    // The CLI must belong to the same codec variant as this test binary.
    let version = plugins_cli(root, &["version", "--json"]);
    expect_ok(&version, "version --json");
    let version_json = parse_json(&version, "version --json");
    assert_eq!(
        version_json["mode"].as_str(),
        Some(expected_cli_mode()),
        "CLI mode must match the variant linked into the acceptance test binary (set TUCKVYN_CLI_BIN to the matching build): {}",
        version.describe()
    );

    let ext_dir = install_plugin(&root.join("plugins"), EXT_ID, EXT_MANIFEST);
    let bundled_dir = install_plugin_in(&root.join("bundled"), BUNDLED_ID, BUNDLED_MANIFEST);
    let abi_dir = install_plugin(&root.join("plugins"), ABI_OLD_ID, ABI_OLD_MANIFEST);

    // Broken plugin directories: discovery records the problem and skips the
    // directory; `list` stays successful and the other plugins stay visible.
    let broken = root.join("plugins");
    fs::create_dir_all(broken.join("broken-manifest")).expect("broken dir");
    fs::write(
        broken.join("broken-manifest").join("plugin.toml"),
        "id = \"broken-manifest\"\nthis is = not [[[ valid toml\n",
    )
    .expect("write broken manifest");
    fs::create_dir_all(broken.join("no-manifest")).expect("no-manifest dir");
    // Directory name differs from the manifest id.
    install_plugin(&broken, "wrong-dir", EXT_MANIFEST);
    // Entry trying to climb out of the plugin directory (the target exists,
    // so only the path rules can reject it).
    fs::write(broken.join("outside.exe"), b"MZ-not-really").expect("outside target");
    install_plugin(
        &broken,
        "escape",
        &EXT_MANIFEST
            .replace(EXT_ID, "escape")
            .replace("\"plugin.bin\"", "\"../outside.exe\""),
    );
    // Absolute entry.
    install_plugin(
        &broken,
        "absolute",
        &EXT_MANIFEST
            .replace(EXT_ID, "absolute")
            .replace("\"plugin.bin\"", "\"/bin/sh\""),
    );
    // Manifest id uses the reserved builtin prefix (directory name matches).
    install_plugin(
        &broken,
        "builtin.fake",
        &EXT_MANIFEST.replace(EXT_ID, "builtin.fake"),
    );

    // --- list --json ---------------------------------------------------------
    let out = plugins_cli(root, &["plugins", "list", "--json"]);
    expect_ok(&out, "plugins list --json");
    assert!(
        out.stderr.trim().is_empty(),
        "list --json should not write to stderr: {}",
        out.describe()
    );
    let json_text = out.stdout.trim().to_owned();
    let value = parse_json(&out, "plugins list --json");
    assert_eq!(
        sorted_keys(&value),
        vec!["plugins"],
        "top-level JSON shape: {json_text}"
    );

    let ids = plugin_ids(&value);
    assert_eq!(
        ids,
        vec![
            "builtin.zip",
            "builtin.tar",
            "builtin.gz",
            "builtin.7z",
            ABI_OLD_ID,
            BUNDLED_ID,
            EXT_ID
        ],
        "built-ins first, then external plugins sorted by id; broken directories must be skipped: {json_text}"
    );
    for invalid in [
        "broken-manifest",
        "no-manifest",
        "wrong-dir",
        "escape",
        "absolute",
        "builtin.fake",
    ] {
        assert!(
            !ids.iter().any(|id| id == invalid),
            "invalid plugin {invalid} must not be listed: {ids:?}"
        );
    }

    let plugins = value["plugins"].as_array().expect("plugins array");
    for plugin in plugins {
        assert_eq!(
            sorted_keys(plugin),
            vec![
                "abi_ok",
                "capabilities",
                "enabled",
                "id",
                "kind",
                "name",
                "source",
                "version"
            ],
            "plugin JSON shape: {plugin}"
        );
        assert!(plugin["name"].is_string(), "{plugin}");
        assert!(plugin["version"].is_string(), "{plugin}");
        assert!(plugin["capabilities"].is_string(), "{plugin}");
    }

    // Built-ins: always enabled, ABI ok, builtin source, archive kind.
    let builtin_versions: Vec<&str> = BUILTIN_IDS
        .iter()
        .map(|id| {
            let plugin = find_plugin(&value, id);
            assert_eq!(plugin["enabled"], true, "{plugin}");
            assert_eq!(plugin["abi_ok"], true, "{plugin}");
            assert_eq!(plugin["source"], "builtin", "{plugin}");
            assert_eq!(plugin["kind"], "archive", "{plugin}");
            assert_ne!(plugin["capabilities"], "none", "{plugin}");
            assert!(
                plugin["version"].as_str().is_some_and(|v| !v.is_empty()),
                "{plugin}"
            );
            plugin["version"].as_str().unwrap()
        })
        .collect();
    assert!(
        builtin_versions.windows(2).all(|pair| pair[0] == pair[1]),
        "built-in entries share the host version: {builtin_versions:?}"
    );
    assert_eq!(find_plugin(&value, "builtin.zip")["name"], "ZIP");
    assert_eq!(find_plugin(&value, "builtin.tar")["name"], "TAR");
    assert_eq!(find_plugin(&value, "builtin.gz")["name"], "GZ");
    assert_eq!(find_plugin(&value, "builtin.7z")["name"], "7z");

    // External user plugin: listed, disabled by default, ABI ok, user source.
    let ext = find_plugin(&value, EXT_ID);
    assert_eq!(ext["name"], "Sample External");
    assert_eq!(ext["version"], "1.2.3");
    assert_eq!(ext["kind"], "archive");
    assert_eq!(ext["capabilities"], "read,list,extract");
    assert_eq!(
        ext["enabled"], false,
        "external plugins start disabled: {ext}"
    );
    assert_eq!(ext["abi_ok"], true, "{ext}");
    assert_eq!(
        ext["source"],
        format!("user:{}", ext_dir.display()),
        "user source label carries the absolute plugin directory"
    );

    // Bundled plugin: same discovery rules, different source label.
    let bundled = find_plugin(&value, BUNDLED_ID);
    assert_eq!(bundled["name"], "Bundled External");
    assert_eq!(bundled["version"], "0.9.0");
    assert_eq!(bundled["kind"], "codec");
    assert_eq!(bundled["capabilities"], "read");
    assert_eq!(bundled["enabled"], false, "{bundled}");
    assert_eq!(bundled["abi_ok"], true, "{bundled}");
    assert_eq!(
        bundled["source"],
        format!("bundled:{}", bundled_dir.display()),
        "bundled source label carries the absolute plugin directory"
    );

    // ABI mismatch: still listed (so the UI can explain it) but never enabled.
    let abi_old = find_plugin(&value, ABI_OLD_ID);
    assert_eq!(abi_old["abi_ok"], false, "{abi_old}");
    assert_eq!(abi_old["enabled"], false, "{abi_old}");
    assert_eq!(abi_old["kind"], "archive");
    assert_eq!(abi_old["capabilities"], "read,list");
    assert_eq!(
        abi_old["source"],
        format!("user:{}", abi_dir.display()),
        "{abi_old}"
    );

    // --- list (text table) ---------------------------------------------------
    let out = plugins_cli(root, &["plugins", "list"]);
    expect_ok(&out, "plugins list");
    let text = out.stdout.trim_end_matches(['\r', '\n']).to_owned();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines.len(),
        1 + ids.len(),
        "one header line plus one line per plugin:\n{text}"
    );
    let header = lines[0];
    assert!(
        header.starts_with("ID"),
        "header starts with ID: {header:?}"
    );
    for column in [
        "ID",
        "NAME",
        "VERSION",
        "KIND",
        "ENABLED",
        "ABI",
        "SOURCE",
        "CAPABILITIES",
    ] {
        assert!(
            header.contains(column),
            "header missing {column}: {header:?}"
        );
    }
    for line in &lines {
        assert!(
            !line.ends_with(' '),
            "table rows must not have trailing spaces: {line:?}"
        );
    }
    let row_for = |id: &str| -> &str {
        lines
            .iter()
            .skip(1)
            .copied()
            .find(|line| line.split_whitespace().next() == Some(id))
            .unwrap_or_else(|| panic!("no text row for {id} in:\n{text}"))
    };
    let zip_row = row_for("builtin.zip");
    assert!(zip_row.contains("ZIP"), "{zip_row}");
    assert!(zip_row.contains("yes"), "{zip_row}");
    assert!(zip_row.contains("ok"), "{zip_row}");
    assert!(zip_row.contains("builtin"), "{zip_row}");
    let ext_row = row_for(EXT_ID);
    assert!(ext_row.contains("Sample External"), "{ext_row}");
    assert!(ext_row.contains("1.2.3"), "{ext_row}");
    assert!(ext_row.contains("no"), "{ext_row}");
    assert!(ext_row.contains("user:"), "{ext_row}");
    assert!(ext_row.contains("read,list,extract"), "{ext_row}");
    let abi_row = row_for(ABI_OLD_ID);
    assert!(
        abi_row.contains("mismatch"),
        "ABI column reports mismatch: {abi_row}"
    );
    assert!(abi_row.contains("no"), "{abi_row}");
    let bundled_row = row_for(BUNDLED_ID);
    assert!(bundled_row.contains("bundled:"), "{bundled_row}");
}

// ---------------------------------------------------------------------------
// enable / disable: persistence, JSON shapes, stable error codes
// ---------------------------------------------------------------------------

#[test]
fn plugins_enable_disable_persist_and_report_stable_errors() {
    let td = tempfile::tempdir().expect("tempdir");
    let root = td.path();
    fs::create_dir_all(root.join("bundled")).expect("bundled dir");
    install_plugin(&root.join("plugins"), EXT_ID, EXT_MANIFEST);
    install_plugin(&root.join("plugins"), ABI_OLD_ID, ABI_OLD_MANIFEST);

    let config = config_path(root);
    assert!(!config.exists(), "no plugins.json before the first change");

    // External plugins start disabled.
    let value = parse_json(
        &plugins_cli(root, &["plugins", "list", "--json"]),
        "list initial",
    );
    assert_eq!(find_plugin(&value, EXT_ID)["enabled"], false);

    // --- enable (text) persists plugins.json ---------------------------------
    let out = plugins_cli(root, &["plugins", "enable", EXT_ID]);
    expect_ok(&out, "enable text");
    assert_eq!(out.stdout.trim(), "plugin 'sample-ext' enabled");
    assert!(config.is_file(), "enable must write plugins.json");
    let config_json = parse_json(
        &CliOutput {
            status: Some(0),
            stdout: String::from_utf8(read_config_bytes(root)).expect("utf-8 config"),
            stderr: String::new(),
        },
        "plugins.json after enable",
    );
    assert_eq!(
        sorted_keys(&config_json),
        vec!["enabled", "version"],
        "persisted configuration shape: {config_json}"
    );
    assert_eq!(config_json["version"], json!(1));
    assert_eq!(
        config_json["enabled"],
        json!({ "sample-ext": true }),
        "only enabled external ids are persisted: {config_json}"
    );
    let value = parse_json(
        &plugins_cli(root, &["plugins", "list", "--json"]),
        "list after enable",
    );
    assert_eq!(find_plugin(&value, EXT_ID)["enabled"], true);

    // --- enable --json ---------------------------------------------------------
    let out = plugins_cli(root, &["plugins", "enable", EXT_ID, "--json"]);
    expect_ok(&out, "enable --json");
    let toggled = parse_json(&out, "enable --json");
    assert_eq!(sorted_keys(&toggled), vec!["enabled", "id"], "{toggled}");
    assert_eq!(toggled, json!({ "id": "sample-ext", "enabled": true }));

    // --- disable (text) removes the entry --------------------------------------
    let out = plugins_cli(root, &["plugins", "disable", EXT_ID]);
    expect_ok(&out, "disable text");
    assert_eq!(out.stdout.trim(), "plugin 'sample-ext' disabled");
    let config_json = parse_json(
        &CliOutput {
            status: Some(0),
            stdout: String::from_utf8(read_config_bytes(root)).expect("utf-8 config"),
            stderr: String::new(),
        },
        "plugins.json after disable",
    );
    assert_eq!(config_json["version"], json!(1));
    assert_eq!(
        config_json["enabled"],
        json!({}),
        "disabled ids are removed: {config_json}"
    );
    let value = parse_json(
        &plugins_cli(root, &["plugins", "list", "--json"]),
        "list after disable",
    );
    assert_eq!(find_plugin(&value, EXT_ID)["enabled"], false);

    // --- enable --json then disable --json -------------------------------------
    let out = plugins_cli(root, &["plugins", "enable", EXT_ID, "--json"]);
    expect_ok(&out, "enable --json again");
    assert_eq!(
        parse_json(&out, "enable --json again"),
        json!({ "id": "sample-ext", "enabled": true })
    );
    let before = read_config_bytes(root);
    let out = plugins_cli(root, &["plugins", "disable", EXT_ID, "--json"]);
    expect_ok(&out, "disable --json");
    let toggled = parse_json(&out, "disable --json");
    assert_eq!(toggled, json!({ "id": "sample-ext", "enabled": false }));
    assert_eq!(sorted_keys(&toggled), vec!["enabled", "id"], "{toggled}");
    assert_ne!(
        before,
        read_config_bytes(root),
        "disable rewrites plugins.json"
    );
    assert_eq!(
        parse_json(
            &CliOutput {
                status: Some(0),
                stdout: String::from_utf8(read_config_bytes(root)).expect("utf-8 config"),
                stderr: String::new(),
            },
            "plugins.json after disable --json",
        )["enabled"],
        json!({})
    );

    // --- built-ins are immutable ------------------------------------------------
    let config_before = read_config_bytes(root);
    for (args, ctx) in [
        (
            vec!["plugins", "enable", "builtin.zip"],
            "enable builtin.zip",
        ),
        (
            vec!["plugins", "disable", "builtin.zip"],
            "disable builtin.zip",
        ),
        (
            vec!["plugins", "enable", "builtin.tar"],
            "enable builtin.tar",
        ),
        (
            vec!["plugins", "disable", "builtin.7z"],
            "disable builtin.7z",
        ),
    ] {
        let out = plugins_cli(root, &args);
        expect_error(&out, "E_PLUGIN_BUILTIN", ctx);
        assert!(
            out.stderr.contains(args[2]),
            "[{ctx}] the message names the rejected id: {}",
            out.describe()
        );
        assert_eq!(
            read_config_bytes(root),
            config_before,
            "[{ctx}] a failed toggle must not rewrite plugins.json"
        );
    }

    // --- unknown ids -----------------------------------------------------------
    for (args, ctx) in [
        (
            vec!["plugins", "enable", "no-such-plugin"],
            "enable unknown",
        ),
        (
            vec!["plugins", "disable", "no-such-plugin"],
            "disable unknown",
        ),
        (vec!["plugins", "test", "no-such-plugin"], "test unknown"),
        (
            vec!["plugins", "test", "no-such-plugin", "--json"],
            "test unknown --json",
        ),
    ] {
        let out = plugins_cli(root, &args);
        expect_error(&out, "E_PLUGIN_NOT_FOUND", ctx);
        assert!(
            out.stderr.contains("no-such-plugin"),
            "[{ctx}] the message names the unknown id: {}",
            out.describe()
        );
    }
    assert_eq!(
        read_config_bytes(root),
        config_before,
        "failed toggles must leave plugins.json untouched"
    );

    // --- ABI mismatch: listed, cannot be enabled or tested ----------------------
    let out = plugins_cli(root, &["plugins", "enable", ABI_OLD_ID]);
    expect_error(&out, "E_PLUGIN_ABI", "enable abi mismatch");
    assert!(out.stderr.contains(ABI_OLD_ID), "{}", out.describe());
    let out = plugins_cli(root, &["plugins", "enable", ABI_OLD_ID, "--json"]);
    expect_error(&out, "E_PLUGIN_ABI", "enable abi mismatch --json");
    let out = plugins_cli(root, &["plugins", "test", ABI_OLD_ID, "--json"]);
    expect_error(&out, "E_PLUGIN_ABI", "test abi mismatch");
    assert_eq!(
        read_config_bytes(root),
        config_before,
        "an ABI-mismatched plugin must never be recorded as enabled"
    );
    let value = parse_json(
        &plugins_cli(root, &["plugins", "list", "--json"]),
        "list after rejected enable",
    );
    let abi_old = find_plugin(&value, ABI_OLD_ID);
    assert_eq!(abi_old["abi_ok"], false, "{abi_old}");
    assert_eq!(abi_old["enabled"], false, "{abi_old}");
    assert!(
        value["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .all(|plugin| plugin["id"] != ABI_OLD_ID || plugin["enabled"] == false),
        "no ABI-mismatched plugin may be enabled: {value}"
    );

    // --- disabled external plugin cannot be tested ------------------------------
    let out = plugins_cli(root, &["plugins", "test", EXT_ID]);
    expect_error(&out, "E_PLUGIN_DISABLED", "test disabled external");
    assert!(out.stderr.contains(EXT_ID), "{}", out.describe());
    let out = plugins_cli(root, &["plugins", "test", EXT_ID, "--json"]);
    expect_error(&out, "E_PLUGIN_DISABLED", "test disabled external --json");
}

// ---------------------------------------------------------------------------
// test: built-in routing, JSON shape, EXIT_PARTIAL on a failed test report
// ---------------------------------------------------------------------------

#[test]
fn plugins_test_checks_builtin_routing_and_json_shape() {
    let td = tempfile::tempdir().expect("tempdir");
    let root = td.path();
    fs::create_dir_all(root.join("plugins")).expect("plugins dir");
    fs::create_dir_all(root.join("bundled")).expect("bundled dir");

    // Build a real ZIP archive through the CLI itself (no fixture needed).
    let src = root.join("probe-src");
    fs::create_dir_all(src.join("nested")).expect("probe source dirs");
    fs::write(src.join("hello.txt"), b"hello from plugins smoke\n").expect("write hello.txt");
    fs::write(src.join("nested").join("deep.txt"), b"deep\n").expect("write deep.txt");
    let archive = root.join("probe.zip");
    let out = plugins_cli(
        root,
        &[
            "create",
            src.to_str().expect("utf-8 src"),
            "-o",
            archive.to_str().expect("utf-8 archive"),
            "--format",
            "zip",
            "--json",
        ],
    );
    expect_ok(&out, "create probe.zip");
    assert!(archive.is_file(), "CLI create must produce probe.zip");

    // --- built-in plugin descriptors: no archive, JSON shape --------------------
    for (id, expected_format) in [
        ("builtin.zip", "zip"),
        ("builtin.tar", "tar"),
        ("builtin.gz", "gz"),
        ("builtin.7z", "7z"),
    ] {
        let out = plugins_cli(root, &["plugins", "test", id, "--json"]);
        expect_ok(&out, &format!("test {id} --json"));
        assert!(
            out.stderr.trim().is_empty(),
            "[test {id}] stdout JSON must not be polluted by stderr: {}",
            out.describe()
        );
        let report = parse_json(&out, &format!("test {id} --json"));
        assert_eq!(
            sorted_keys(&report),
            vec!["id", "message", "ok"],
            "test report JSON shape for {id}: {report}"
        );
        assert_eq!(report["id"], id, "{report}");
        assert_eq!(report["ok"], true, "{report}");
        let message = report["message"].as_str().expect("message string");
        assert!(
            message.starts_with("built-in plugin handles: "),
            "built-in descriptor message for {id}: {message:?}"
        );
        let formats = message.trim_start_matches("built-in plugin handles: ");
        assert!(
            formats.split(", ").any(|name| name == expected_format),
            "built-in {id} should handle {expected_format:?}: {message:?}"
        );
    }

    // Text form of a passing test.
    let out = plugins_cli(root, &["plugins", "test", "builtin.zip"]);
    expect_ok(&out, "test builtin.zip text");
    assert_eq!(
        out.stdout.trim(),
        "plugin 'builtin.zip': OK - built-in plugin handles: zip"
    );

    // --- probe a real archive: correct built-in routes it -----------------------
    let out = plugins_cli(
        root,
        &[
            "plugins",
            "test",
            "builtin.zip",
            "--archive",
            archive.to_str().unwrap(),
            "--json",
        ],
    );
    expect_ok(&out, "test builtin.zip --archive probe.zip");
    let report = parse_json(&out, "test builtin.zip --archive probe.zip");
    assert_eq!(
        sorted_keys(&report),
        vec!["id", "message", "ok"],
        "{report}"
    );
    assert_eq!(report["id"], "builtin.zip");
    assert_eq!(report["ok"], true);
    assert_eq!(
        report["message"], "archive detected as zip and routed to builtin.zip",
        "{report}"
    );
    let out = plugins_cli(
        root,
        &[
            "plugins",
            "test",
            "builtin.zip",
            "--archive",
            archive.to_str().unwrap(),
        ],
    );
    expect_ok(&out, "test builtin.zip --archive text");
    assert_eq!(
        out.stdout.trim(),
        "plugin 'builtin.zip': OK - archive detected as zip and routed to builtin.zip"
    );

    // --- probe a real archive: wrong built-in reports ok:false, exit 3 ----------
    let out = plugins_cli(
        root,
        &[
            "plugins",
            "test",
            "builtin.tar",
            "--archive",
            archive.to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(
        out.status,
        Some(3),
        "a failed test report exits with the partial-failure code 3:\n{}",
        out.describe()
    );
    assert!(
        out.stderr.trim().is_empty(),
        "a structured failed report is not a CLI error and writes nothing to stderr:\n{}",
        out.describe()
    );
    let report = parse_json(&out, "test builtin.tar --archive probe.zip");
    assert_eq!(
        sorted_keys(&report),
        vec!["id", "message", "ok"],
        "{report}"
    );
    assert_eq!(report["id"], "builtin.tar");
    assert_eq!(report["ok"], false);
    assert_eq!(
        report["message"], "archive detected as zip and routed to builtin.zip, not builtin.tar",
        "{report}"
    );
    for wrong in ["builtin.gz", "builtin.7z"] {
        let out = plugins_cli(
            root,
            &[
                "plugins",
                "test",
                wrong,
                "--archive",
                archive.to_str().unwrap(),
                "--json",
            ],
        );
        assert_eq!(
            out.status,
            Some(3),
            "[{wrong}] {}\n{}",
            out.describe(),
            out.describe()
        );
        let report = parse_json(&out, &format!("test {wrong} --archive probe.zip"));
        assert_eq!(report["id"], wrong, "{report}");
        assert_eq!(report["ok"], false, "{report}");
        assert_eq!(
            report["message"],
            format!("archive detected as zip and routed to builtin.zip, not {wrong}"),
            "{report}"
        );
    }
    let out = plugins_cli(
        root,
        &[
            "plugins",
            "test",
            "builtin.tar",
            "--archive",
            archive.to_str().unwrap(),
        ],
    );
    assert_eq!(out.status, Some(3), "{}", out.describe());
    assert_eq!(
        out.stdout.trim(),
        "plugin 'builtin.tar': FAILED - archive detected as zip and routed to builtin.zip, not builtin.tar"
    );

    // Unknown built-in ids are ordinary not-found errors, not exit 3.
    let out = plugins_cli(root, &["plugins", "test", "builtin.rar", "--json"]);
    expect_error(&out, "E_PLUGIN_NOT_FOUND", "test builtin.rar");
}

// ---------------------------------------------------------------------------
// hostile manifests and non-protocol plugin executables
// ---------------------------------------------------------------------------

#[test]
fn plugins_reject_hostile_manifests_and_bad_protocol_peers() {
    let td = tempfile::tempdir().expect("tempdir");
    let root = td.path();
    fs::create_dir_all(root.join("plugins")).expect("plugins dir");
    fs::create_dir_all(root.join("bundled")).expect("bundled dir");
    let plugins = root.join("plugins");

    // A real executable outside the plugin directory that a hostile manifest
    // tries to reach through `..`; only the entry-path rules stand in the way.
    fs::write(plugins.join("outside.exe"), b"MZ-not-really-an-executable").expect("outside file");
    install_plugin(
        &plugins,
        "escape-relative",
        &EXT_MANIFEST
            .replace(EXT_ID, "escape-relative")
            .replace("\"plugin.bin\"", "\"../outside.exe\""),
    );
    // Nested traversal and a backslash-separated Windows-style traversal.
    install_plugin(
        &plugins,
        "escape-nested",
        &EXT_MANIFEST
            .replace(EXT_ID, "escape-nested")
            .replace("\"plugin.bin\"", "\"sub/../../outside.exe\""),
    );
    install_plugin(
        &plugins,
        "escape-backslash",
        &EXT_MANIFEST
            .replace(EXT_ID, "escape-backslash")
            .replace("\"plugin.bin\"", "\"..\\\\outside.exe\""),
    );
    // Absolute POSIX path and an absolute Windows path.
    install_plugin(
        &plugins,
        "escape-abs-unix",
        &EXT_MANIFEST
            .replace(EXT_ID, "escape-abs-unix")
            .replace("\"plugin.bin\"", "\"/bin/sh\""),
    );
    install_plugin(
        &plugins,
        "escape-abs-win",
        &EXT_MANIFEST
            .replace(EXT_ID, "escape-abs-win")
            .replace("\"plugin.bin\"", "'C:/Windows/System32/cmd.exe'"),
    );
    // A symlink inside the plugin directory that points at an executable
    // outside it is rejected after canonicalisation (Unix only; on Windows
    // creating symlinks usually needs extra privileges).
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let dir = plugins.join("escape-symlink");
        fs::create_dir_all(&dir).expect("symlink plugin dir");
        fs::write(
            dir.join("plugin.toml"),
            EXT_MANIFEST.replace(EXT_ID, "escape-symlink"),
        )
        .expect("symlink manifest");
        let outside = root.join("outside-unix-exe");
        fs::write(&outside, b"#!/bin/sh\nexit 0\n").expect("outside unix exe");
        make_executable(&outside);
        symlink(&outside, dir.join("plugin.bin")).expect("create symlink entry");
    }
    // Invalid manifest id and id that collides with a built-in prefix.
    install_plugin(
        &plugins,
        "builtin.zip",
        &EXT_MANIFEST.replace(EXT_ID, "builtin.zip"),
    );
    // Unparsable TOML.
    let broken = plugins.join("broken-toml");
    fs::create_dir_all(&broken).expect("broken dir");
    fs::write(
        broken.join("plugin.toml"),
        "id = \"broken-toml\"\n[capabilities\n",
    )
    .expect("broken toml");
    // An empty capability set is semantically invalid.
    install_plugin(
        &plugins,
        "no-caps",
        &EXT_MANIFEST.replace(EXT_ID, "no-caps").replace(
            "read = true, list = true, extract = true",
            "read = false, list = false, extract = false",
        ),
    );
    // A non-semver version.
    install_plugin(
        &plugins,
        "bad-version",
        &EXT_MANIFEST
            .replace(EXT_ID, "bad-version")
            .replace("\"1.2.3\"", "\"not-semver\""),
    );

    // A valid manifest whose entry is a real executable that is not a protocol
    // peer: a copy of the tuckvyn CLI itself (with no arguments it prints usage
    // on stderr and exits non-zero without answering on stdout).
    let crash_dir = plugins.join(CRASH_ID);
    fs::create_dir_all(&crash_dir).expect("crash plugin dir");
    fs::write(crash_dir.join("plugin.toml"), CRASH_MANIFEST).expect("crash manifest");
    let crash_entry = crash_dir.join(entry_name());
    fs::copy(common::cli_bin(), &crash_entry).expect("copy CLI as non-protocol plugin entry");
    make_executable(&crash_entry);

    // Discovery succeeds even with every hostile directory present, and none of
    // the rejected manifests shows up as a plugin.
    let out = plugins_cli(root, &["plugins", "list", "--json"]);
    expect_ok(&out, "plugins list --json with hostile manifests");
    let value = parse_json(&out, "plugins list --json with hostile manifests");
    let ids = plugin_ids(&value);
    assert_eq!(
        ids,
        vec![
            "builtin.zip",
            "builtin.tar",
            "builtin.gz",
            "builtin.7z",
            CRASH_ID
        ],
        "only the four built-ins and the valid external plugin may be listed: {value}"
    );
    for rejected in [
        "escape-relative",
        "escape-nested",
        "escape-backslash",
        "escape-abs-unix",
        "escape-abs-win",
        "escape-symlink",
        "broken-toml",
        "no-caps",
        "bad-version",
    ] {
        assert!(
            !ids.iter().any(|id| id == rejected),
            "hostile/invalid plugin {rejected} must not be listed: {ids:?}"
        );
        let out = plugins_cli(root, &["plugins", "enable", rejected]);
        expect_error(
            &out,
            "E_PLUGIN_NOT_FOUND",
            &format!("enable rejected plugin {rejected}"),
        );
        let out = plugins_cli(root, &["plugins", "test", rejected, "--json"]);
        expect_error(
            &out,
            "E_PLUGIN_NOT_FOUND",
            &format!("test rejected plugin {rejected}"),
        );
    }
    // The hostile manifest that named a built-in id must not have replaced the
    // built-in entry.
    let zip = find_plugin(&value, "builtin.zip");
    assert_eq!(zip["source"], "builtin", "{zip}");
    assert_eq!(zip["name"], "ZIP", "{zip}");
    assert_eq!(zip["enabled"], true, "{zip}");

    // --- non-protocol peer: enable succeeds, test fails with a stable code ------
    let out = plugins_cli(root, &["plugins", "enable", CRASH_ID, "--json"]);
    expect_ok(&out, "enable crash-ext --json");
    assert_eq!(
        parse_json(&out, "enable crash-ext"),
        json!({ "id": "crash-ext", "enabled": true })
    );
    let value = parse_json(
        &plugins_cli(root, &["plugins", "list", "--json"]),
        "list after enabling crash-ext",
    );
    assert_eq!(find_plugin(&value, CRASH_ID)["enabled"], true);

    let out = plugins_cli(root, &["plugins", "test", CRASH_ID, "--json"]);
    expect_error(&out, "E_PLUGIN_CRASHED", "test non-protocol peer");
    assert!(
        out.stderr.contains(CRASH_ID),
        "the crash report names the plugin: {}",
        out.describe()
    );
    // The plugin's own stdout must never leak into the CLI's stdout.
    assert!(out.stdout.trim().is_empty(), "{}", out.describe());

    // Disabling stops the plugin from being run at all.
    let out = plugins_cli(root, &["plugins", "disable", CRASH_ID, "--json"]);
    expect_ok(&out, "disable crash-ext --json");
    assert_eq!(
        parse_json(&out, "disable crash-ext"),
        json!({ "id": "crash-ext", "enabled": false })
    );
    let out = plugins_cli(root, &["plugins", "test", CRASH_ID]);
    expect_error(&out, "E_PLUGIN_DISABLED", "test crash-ext after disable");
}

// ---------------------------------------------------------------------------
// malformed / unsupported configuration: stable E_PLUGIN_CONFIG, no writes
// ---------------------------------------------------------------------------

#[test]
fn plugins_report_malformed_or_unsupported_configuration_without_overwriting_it() {
    for (label, content) in [
        ("malformed JSON", "{ \"version\": 1, \"enabled\": { "),
        ("unsupported version", "{ \"version\": 2, \"enabled\": {} }"),
        ("wrong field type", "{ \"version\": 1, \"enabled\": [] }"),
    ] {
        let td = tempfile::tempdir().expect("tempdir");
        let root = td.path();
        fs::create_dir_all(root.join("plugins")).expect("plugins dir");
        fs::create_dir_all(root.join("bundled")).expect("bundled dir");
        install_plugin(&root.join("plugins"), EXT_ID, EXT_MANIFEST);
        let config = config_path(root);
        fs::write(&config, content).expect("write bad config");
        let before = fs::read(&config).expect("read bad config");

        for (args, ctx) in [
            (vec!["plugins", "list", "--json"], "list --json"),
            (vec!["plugins", "list"], "list text"),
            (vec!["plugins", "enable", EXT_ID], "enable"),
            (vec!["plugins", "disable", EXT_ID], "disable"),
            (
                vec!["plugins", "test", "builtin.zip", "--json"],
                "test builtin.zip",
            ),
        ] {
            let out = plugins_cli(root, &args);
            expect_error(&out, "E_PLUGIN_CONFIG", &format!("{label}: {ctx}"));
            assert!(
                out.stderr.contains("plugins.json"),
                "[{label}: {ctx}] the message names the configuration file: {}",
                out.describe()
            );
            assert_eq!(
                fs::read(&config).expect("config still readable"),
                before,
                "[{label}: {ctx}] a failed command must not rewrite the broken plugins.json"
            );
        }
    }
}
