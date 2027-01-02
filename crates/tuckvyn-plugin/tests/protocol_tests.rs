//! External process plugin protocol v1 tests: JSON Lines over stdio, process
//! isolation, limits (timeout, response line size), error mapping and
//! destination verification. Uses the mock plugin binary built from
//! `tests/support/mock_plugin.rs`.

mod common;

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use common::{install_mock, install_plugin, mock_manifest, pids, registry};
use tuckvyn_plugin::{
    DEFAULT_MAX_RESPONSE_BYTES, DEFAULT_TIMEOUT, ExternalPlugin, Manifest, PROTOCOL_VERSION,
    PluginError, PluginOp, PluginRequest, PluginRuntime, PluginSource,
};

fn archive(root: &Path, name: &str) -> std::path::PathBuf {
    let path = root.join(name);
    fs::write(&path, b"mock archive bytes").unwrap();
    path
}

fn external(root: &Path, mode: &str) -> (ExternalPlugin, std::path::PathBuf) {
    let dir = install_mock(root, mode);
    let registry = registry(root);
    let plugin = registry
        .external(&format!("mock-{mode}"))
        .unwrap_or_else(|| panic!("mock-{mode} should be loaded"))
        .clone();
    (plugin, dir)
}

#[test]
fn protocol_constants_and_request_shape_are_v1() {
    assert_eq!(PROTOCOL_VERSION, 1);
    assert_eq!(DEFAULT_TIMEOUT, Duration::from_secs(30));
    assert_eq!(DEFAULT_MAX_RESPONSE_BYTES, 4 * 1024 * 1024);
    let runtime = PluginRuntime::default();
    assert_eq!(runtime.timeout, Duration::from_secs(30));
    assert_eq!(runtime.max_response_bytes, 4 * 1024 * 1024);

    let request = PluginRequest::new(
        PluginOp::Read,
        "/archives/a.tar",
        "dir/file.txt",
        "/tmp/out",
    );
    let value = serde_json::to_value(&request).unwrap();
    assert_eq!(
        value,
        serde_json::json!({
            "v": 1,
            "op": "read",
            "archive": "/archives/a.tar",
            "entry": "dir/file.txt",
            "dest": "/tmp/out"
        })
    );
    // One line, no embedded newline.
    let line = serde_json::to_string(&request).unwrap();
    assert!(!line.contains('\n'));

    for (op, name) in [
        (PluginOp::Probe, "probe"),
        (PluginOp::List, "list"),
        (PluginOp::Read, "read"),
        (PluginOp::Extract, "extract"),
    ] {
        assert_eq!(op.as_str(), name);
        assert_eq!(serde_json::to_value(op).unwrap(), serde_json::json!(name));
    }
}

#[test]
fn plugin_env_injects_new_names_and_deprecated_aliases_with_same_values() {
    use tuckvyn_plugin::{
        DEPRECATED_ENV_PLUGIN_ID, DEPRECATED_ENV_PROTOCOL, ENV_PLUGIN_ID, ENV_PROTOCOL,
    };

    assert_eq!(ENV_PROTOCOL, "TUCKVYN_PLUGIN_PROTOCOL");
    assert_eq!(ENV_PLUGIN_ID, "TUCKVYN_PLUGIN_ID");
    assert_eq!(DEPRECATED_ENV_PROTOCOL, "TUCKUYN_PLUGIN_PROTOCOL");
    assert_eq!(DEPRECATED_ENV_PLUGIN_ID, "TUCKUYN_PLUGIN_ID");

    let temp = tempfile::tempdir().unwrap();
    let (plugin, plugin_dir) = external(temp.path(), "envdump");
    let runtime = PluginRuntime::default();

    // Stale values inherited from the host environment must be overwritten
    // by the values the host injects for the plugin process.
    // SAFETY: this test is the only one in this binary that mutates the
    // process environment, and it restores every variable before returning.
    unsafe {
        std::env::set_var(ENV_PROTOCOL, "99");
        std::env::set_var(DEPRECATED_ENV_PROTOCOL, "98");
        std::env::set_var(ENV_PLUGIN_ID, "stale-new-id");
        std::env::set_var(DEPRECATED_ENV_PLUGIN_ID, "stale-old-id");
    }
    let result = plugin.probe(None, &runtime);
    unsafe {
        std::env::remove_var(ENV_PROTOCOL);
        std::env::remove_var(DEPRECATED_ENV_PROTOCOL);
        std::env::remove_var(ENV_PLUGIN_ID);
        std::env::remove_var(DEPRECATED_ENV_PLUGIN_ID);
    }
    assert_eq!(result.unwrap(), None);

    let raw = fs::read_to_string(plugin_dir.join("env.json")).unwrap();
    let recorded: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let expected_protocol = PROTOCOL_VERSION.to_string();
    assert_eq!(
        recorded["TUCKVYN_PLUGIN_PROTOCOL"],
        expected_protocol.as_str(),
        "{recorded}"
    );
    assert_eq!(
        recorded["TUCKUYN_PLUGIN_PROTOCOL"],
        expected_protocol.as_str(),
        "{recorded}"
    );
    assert_eq!(recorded["TUCKVYN_PLUGIN_ID"], "mock-envdump", "{recorded}");
    assert_eq!(recorded["TUCKUYN_PLUGIN_ID"], "mock-envdump", "{recorded}");
    // Both spellings carry the same value, so a plugin preferring the new
    // name and falling back to the old one always sees consistent data.
    assert_eq!(
        recorded["TUCKVYN_PLUGIN_PROTOCOL"],
        recorded["TUCKUYN_PLUGIN_PROTOCOL"]
    );
    assert_eq!(recorded["TUCKVYN_PLUGIN_ID"], recorded["TUCKUYN_PLUGIN_ID"]);
}
#[test]
fn good_plugin_handshake_probe_list_read_extract() {
    let temp = tempfile::tempdir().unwrap();
    let (plugin, plugin_dir) = external(temp.path(), "good");
    let runtime = PluginRuntime::default();
    let tar = archive(temp.path(), "sample.tar");
    let bin = archive(temp.path(), "sample.bin");

    // Handshake: no archive, empty format in response maps to None.
    assert_eq!(plugin.probe(None, &runtime).unwrap(), None);
    // Format detection by the plugin.
    assert_eq!(
        plugin.probe(Some(&tar), &runtime).unwrap().as_deref(),
        Some("tar")
    );
    assert_eq!(plugin.probe(Some(&bin), &runtime).unwrap(), None);

    let entries = plugin.list(&tar, &runtime).unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].path, "a.txt");
    assert!(!entries[0].is_dir);
    assert_eq!(entries[0].size, Some(5));
    assert_eq!(entries[0].modified, Some(1_700_000_000));
    assert_eq!(entries[1].path, "dir");
    assert!(entries[1].is_dir);
    assert_eq!(entries[1].size, None);

    // read writes the entry into dest (creating missing parent directories).
    let dest = temp.path().join("out").join("nested").join("a.txt");
    assert_eq!(plugin.read(&tar, "a.txt", &dest, &runtime).unwrap(), 5);
    assert_eq!(fs::read(&dest).unwrap(), b"hello");

    // A stale destination file is replaced; success is measured against dest.
    fs::write(
        &dest,
        b"stale contents that are much longer than five bytes",
    )
    .unwrap();
    assert_eq!(plugin.read(&tar, "a.txt", &dest, &runtime).unwrap(), 5);
    assert_eq!(fs::read(&dest).unwrap(), b"hello");

    let out_dir = temp.path().join("extracted");
    let outcome = plugin.extract(&tar, &out_dir, &runtime).unwrap();
    assert_eq!(outcome.files, Some(1));
    assert_eq!(outcome.bytes, Some(5));
    assert_eq!(fs::read(out_dir.join("a.txt")).unwrap(), b"hello");

    // Each call spawned a fresh process: handshake + 2 probes + list + 2 reads + extract.
    let pids = pids(&plugin_dir);
    assert_eq!(pids.len(), 7, "pids: {pids:?}");
    assert!(pids.iter().all(|pid| *pid != std::process::id()));
    assert!(pids.iter().all(|pid| *pid != 0));
}

#[test]
fn each_request_runs_in_an_isolated_process() {
    let temp = tempfile::tempdir().unwrap();
    let (plugin, plugin_dir) = external(temp.path(), "good");
    let runtime = PluginRuntime::default();
    let tar = archive(temp.path(), "sample.tar");

    plugin.probe(None, &runtime).unwrap();
    plugin.list(&tar, &runtime).unwrap();

    let pids = pids(&plugin_dir);
    assert_eq!(pids.len(), 2, "pids: {pids:?}");
    assert_ne!(pids[0], pids[1], "each request must run in its own process");
    assert!(
        pids.iter().all(|pid| *pid != std::process::id()),
        "never in the host process"
    );
}

#[test]
fn plugin_error_response_is_mapped_to_failed() {
    let temp = tempfile::tempdir().unwrap();
    let (plugin, _dir) = external(temp.path(), "fail");
    let runtime = PluginRuntime::default();
    let tar = archive(temp.path(), "sample.tar");

    for result in [
        plugin.probe(None, &runtime).map(|_| ()),
        plugin.list(&tar, &runtime).map(|_| ()),
        plugin
            .read(&tar, "a.txt", &temp.path().join("out.txt"), &runtime)
            .map(|_| ()),
        plugin
            .extract(&tar, &temp.path().join("out"), &runtime)
            .map(|_| ()),
    ] {
        let error = result.expect_err("mock-fail always fails");
        assert_eq!(error.code(), "E_PLUGIN_FAILED", "{error}");
        match &error {
            PluginError::Failed { id, code, message } => {
                assert_eq!(id.as_str(), "mock-fail");
                assert_eq!(*code, "E_MOCK");
                assert_eq!(message, "mock failure");
            }
            other => panic!("unexpected error: {other:?}"),
        }
        assert!(error.to_string().contains("E_MOCK"), "{error}");
        assert!(error.to_string().contains("mock failure"), "{error}");
    }
    // Failed read must not leave a fabricated destination behind.
    assert!(!temp.path().join("out.txt").exists());
}

#[test]
fn abnormal_exit_is_mapped_to_crashed_with_stderr() {
    let temp = tempfile::tempdir().unwrap();
    let (crash, _dir) = external(temp.path(), "crash");
    let runtime = PluginRuntime::default();

    let error = crash.probe(None, &runtime).expect_err("mock-crash exits 3");
    assert_eq!(error.code(), "E_PLUGIN_CRASHED", "{error}");
    match &error {
        PluginError::Crashed { id, status, stderr } => {
            assert_eq!(id.as_str(), "mock-crash");
            assert!(status.contains('3'), "{status}");
            assert!(stderr.contains("mock exploded"), "{stderr}");
        }
        other => panic!("unexpected error: {other:?}"),
    }
    let message = error.to_string();
    assert!(message.contains("exited abnormally"), "{message}");
    assert!(message.contains("exit code 3"), "{message}");
    assert!(message.contains("mock exploded"), "{message}");

    // A non-zero exit after a valid success line is still a crash.
    let temp = tempfile::tempdir().unwrap();
    let (crash_after, _dir) = external(temp.path(), "crashafter");
    let error = crash_after
        .probe(None, &runtime)
        .expect_err("mock-crashafter exits 2");
    assert_eq!(error.code(), "E_PLUGIN_CRASHED", "{error}");
    assert!(error.to_string().contains("exit code 2"), "{error}");

    // Missing executable: never a panic, always a mapped error.
    let mut missing = crash.clone();
    missing.entry = temp.path().join("no-such-binary");
    let error = missing.probe(None, &runtime).expect_err("missing binary");
    assert_eq!(error.code(), "E_PLUGIN_IO", "{error}");
}

#[test]
fn bad_protocol_responses_are_rejected() {
    let runtime = PluginRuntime::default();

    let temp = tempfile::tempdir().unwrap();
    let (badjson, _) = external(temp.path(), "badjson");
    let error = badjson.probe(None, &runtime).expect_err("invalid JSON");
    assert_eq!(error.code(), "E_PLUGIN_PROTOCOL", "{error}");
    assert!(error.to_string().contains("invalid JSON"), "{error}");
    assert!(matches!(&error, PluginError::Protocol { id, .. } if id == "mock-badjson"));

    let temp = tempfile::tempdir().unwrap();
    let (badversion, _) = external(temp.path(), "badversion");
    let error = badversion
        .probe(None, &runtime)
        .expect_err("protocol version 2");
    assert_eq!(error.code(), "E_PLUGIN_PROTOCOL", "{error}");
    assert!(
        error
            .to_string()
            .contains("unsupported response protocol version 2"),
        "{error}"
    );

    let temp = tempfile::tempdir().unwrap();
    let (empty, _) = external(temp.path(), "empty");
    let error = empty.probe(None, &runtime).expect_err("no response line");
    assert_eq!(error.code(), "E_PLUGIN_PROTOCOL", "{error}");
    assert!(error.to_string().contains("no response line"), "{error}");

    let temp = tempfile::tempdir().unwrap();
    let (badfail, _) = external(temp.path(), "badfail");
    let error = badfail
        .probe(None, &runtime)
        .expect_err("error without message");
    assert_eq!(error.code(), "E_PLUGIN_PROTOCOL", "{error}");
    assert!(
        error.to_string().contains("'code' and 'message'"),
        "{error}"
    );

    let temp = tempfile::tempdir().unwrap();
    let (noentries, _) = external(temp.path(), "noentries");
    let tar = archive(temp.path(), "sample.tar");
    let error = noentries
        .list(&tar, &runtime)
        .expect_err("list without entries");
    assert_eq!(error.code(), "E_PLUGIN_PROTOCOL", "{error}");
    assert!(error.to_string().contains("entries"), "{error}");
}

#[test]
fn read_verifies_the_destination_file() {
    let runtime = PluginRuntime::default();

    // Success response without writing dest.
    let temp = tempfile::tempdir().unwrap();
    let (noread, _) = external(temp.path(), "noread");
    let tar = archive(temp.path(), "sample.tar");
    let dest = temp.path().join("out.txt");
    let error = noread
        .read(&tar, "a.txt", &dest, &runtime)
        .expect_err("dest missing");
    assert_eq!(error.code(), "E_PLUGIN_PROTOCOL", "{error}");
    assert!(error.to_string().contains("destination"), "{error}");
    assert!(error.to_string().contains("missing"), "{error}");
    assert!(!dest.exists());

    // Reported size does not match the bytes actually written.
    let temp = tempfile::tempdir().unwrap();
    let (wrongsize, _) = external(temp.path(), "wrongsize");
    let tar = archive(temp.path(), "sample.tar");
    let dest = temp.path().join("out.txt");
    let error = wrongsize
        .read(&tar, "a.txt", &dest, &runtime)
        .expect_err("size mismatch");
    assert_eq!(error.code(), "E_PLUGIN_PROTOCOL", "{error}");
    assert!(error.to_string().contains("999"), "{error}");
    assert!(error.to_string().contains("5 bytes"), "{error}");
    // The plugin did write the file; the mismatch is still reported.
    assert_eq!(fs::read(&dest).unwrap(), b"hello");
}

#[test]
fn response_line_limit_is_enforced() {
    let temp = tempfile::tempdir().unwrap();
    let (plugin, _dir) = external(temp.path(), "big");

    // Default limit (4 MiB) accepts the ~64 KiB response.
    let outcome = plugin.probe(None, &PluginRuntime::default()).unwrap();
    assert_eq!(outcome.map(|format| format.len()), Some(64 * 1024));

    // A tighter limit rejects it.
    let runtime = PluginRuntime {
        timeout: Duration::from_secs(10),
        max_response_bytes: 1024,
    };
    let error = plugin
        .probe(None, &runtime)
        .expect_err("oversized response line");
    assert_eq!(error.code(), "E_PLUGIN_PROTOCOL", "{error}");
    assert!(error.to_string().contains("exceeds"), "{error}");
    assert!(error.to_string().contains("1024"), "{error}");

    // The default advertised limit is exactly 4 MiB.
    assert_eq!(PluginRuntime::default().max_response_bytes, 4 * 1024 * 1024);
}

#[test]
fn hung_plugin_is_killed_after_the_timeout() {
    let temp = tempfile::tempdir().unwrap();
    let (plugin, _dir) = external(temp.path(), "hang");
    let runtime = PluginRuntime {
        timeout: Duration::from_millis(800),
        max_response_bytes: 4 * 1024 * 1024,
    };

    let started = Instant::now();
    let error = plugin
        .probe(None, &runtime)
        .expect_err("mock-hang sleeps for 30s");
    let elapsed = started.elapsed();
    assert_eq!(error.code(), "E_PLUGIN_TIMEOUT", "{error}");
    assert!(
        matches!(&error, PluginError::Timeout { id, .. } if id == "mock-hang"),
        "{error:?}"
    );
    assert!(error.to_string().contains("timed out"), "{error}");
    assert!(
        elapsed < Duration::from_secs(10),
        "timeout should abort well before the plugin's 30s sleep, took {elapsed:?}"
    );

    // The default runtime limit is 30 seconds.
    assert_eq!(PluginRuntime::default().timeout, Duration::from_secs(30));
}

#[test]
fn unsafe_or_invalid_requests_are_rejected_before_spawning() {
    let temp = tempfile::tempdir().unwrap();
    let (plugin, plugin_dir) = external(temp.path(), "good");
    let runtime = PluginRuntime::default();
    let tar = archive(temp.path(), "sample.tar");
    let dest = temp.path().join("out.txt");

    for bad_entry in [
        "../escape.txt",
        "..",
        "a/../../escape.txt",
        "/etc/passwd",
        "a\\..\\b",
        "C:/x",
        "",
        "a//b",
    ] {
        let error = plugin
            .read(&tar, bad_entry, &dest, &runtime)
            .expect_err(&format!("entry {bad_entry:?} must be rejected"));
        assert_eq!(
            error.code(),
            "E_PLUGIN_PATH",
            "entry {bad_entry:?}: {error}"
        );
    }
    assert!(!dest.exists());

    // Missing archive and directory archive.
    let missing = temp.path().join("missing.tar");
    let error = plugin
        .list(&missing, &runtime)
        .expect_err("missing archive");
    assert_eq!(error.code(), "E_PLUGIN_IO", "{error}");
    let error = plugin
        .probe(Some(&missing), &runtime)
        .expect_err("missing archive probe");
    assert_eq!(error.code(), "E_PLUGIN_IO", "{error}");
    let dir_as_archive = temp.path().join("a-directory");
    fs::create_dir_all(&dir_as_archive).unwrap();
    let error = plugin
        .read(&dir_as_archive, "a.txt", &dest, &runtime)
        .expect_err("directory archive");
    assert_eq!(error.code(), "E_PLUGIN_IO", "{error}");

    // Destination that is a directory is refused.
    let dest_dir = temp.path().join("dest-dir");
    fs::create_dir_all(&dest_dir).unwrap();
    let error = plugin
        .read(&tar, "a.txt", &dest_dir, &runtime)
        .expect_err("dest is a directory");
    assert_eq!(error.code(), "E_PLUGIN_IO", "{error}");

    // Unsupported request protocol version is refused by `call` directly.
    let mut request = PluginRequest::new(PluginOp::Probe, "", "", "");
    request.v = 2;
    let error = plugin.call(&request, &runtime).expect_err("request v2");
    assert_eq!(error.code(), "E_PLUGIN_PROTOCOL", "{error}");

    assert!(
        pids(&plugin_dir).is_empty(),
        "no plugin process may be spawned for rejected requests"
    );
}

#[test]
fn abi_incompatible_plugin_is_refused_even_when_called_directly() {
    let temp = tempfile::tempdir().unwrap();
    let dir = install_plugin(
        &temp.path().join("plugins"),
        "future",
        &mock_manifest("future", "2"),
    );
    let manifest =
        Manifest::parse(&mock_manifest("future", "2"), &dir.join("plugin.toml")).unwrap();
    let entry = dir.join(common::mock_file_name());
    let plugin = ExternalPlugin {
        manifest,
        dir: dir.clone(),
        entry,
        source: PluginSource::User(dir.clone()),
        abi_ok: false,
    };
    let runtime = PluginRuntime::default();

    let error = plugin
        .probe(None, &runtime)
        .expect_err("ABI 2 plugin must not run");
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
        other => panic!("unexpected error: {other:?}"),
    }
    assert!(
        pids(&dir).is_empty(),
        "ABI-incompatible plugin must never be spawned"
    );

    let archive = archive(temp.path(), "sample.tar");
    let error = plugin
        .read(&archive, "a.txt", &temp.path().join("out"), &runtime)
        .expect_err("ABI check happens before the process is spawned");
    assert_eq!(error.code(), "E_PLUGIN_ABI", "{error}");
    assert!(
        pids(&dir).is_empty(),
        "ABI-incompatible plugin must never be spawned"
    );
}

#[test]
fn registry_test_reports_external_probe_outcomes() {
    let temp = tempfile::tempdir().unwrap();
    let tar = archive(temp.path(), "sample.tar");
    let bin = archive(temp.path(), "sample.bin");

    install_mock(temp.path(), "good");
    install_mock(temp.path(), "fail");
    install_mock(temp.path(), "crash");
    let mut registry = registry(temp.path());
    for id in ["mock-good", "mock-fail", "mock-crash"] {
        registry.set_enabled(id, true).unwrap();
    }

    let report = registry.test("mock-good", Some(&tar)).unwrap();
    assert!(report.ok);
    assert_eq!(report.id, "mock-good");
    assert_eq!(report.message, "probe succeeded (format: tar)");

    let report = registry.test("mock-good", Some(&bin)).unwrap();
    assert!(report.ok);
    assert_eq!(
        report.message,
        "probe succeeded (plugin did not recognise the archive format)"
    );

    let report = registry.test("mock-good", None).unwrap();
    assert!(report.ok);
    assert_eq!(report.message, "handshake succeeded");

    // A well-formed error response from a plugin is a successful *test* that
    // reports the plugin's failure.
    let report = registry.test("mock-fail", None).unwrap();
    assert!(!report.ok);
    assert_eq!(report.message, "plugin reported [E_MOCK] mock failure");

    // A broken protocol or crash is an error of the test itself.
    let error = registry
        .test("mock-crash", None)
        .expect_err("crash is an error");
    assert_eq!(error.code(), "E_PLUGIN_CRASHED", "{error}");
}
