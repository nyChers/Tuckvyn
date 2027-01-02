//! Integration tests for `tuckvyn shell install|uninstall|status|run` (F-03).
//!
//! Every test runs the real `tuckvyn` binary. Registry and file writes are
//! redirected to a throwaway `--root` prefix (a subkey of
//! `HKCU\Software` on Windows, a temporary fake home on Linux/macOS), so the
//! user's real shell integration is never touched and the probe key is
//! removed again on drop even if a test fails.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

/// Runs one test at a time. The tests spawn real processes, and process-launch
/// load from sibling tests would stretch the short `compress-zip` aggregation
/// window and make the concurrent test flaky for reasons unrelated to the code.
fn serial() -> MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_tuckvyn")
}

fn tuckvyn(args: &[&str]) -> Output {
    Command::new(binary())
        .args(args)
        .output()
        .expect("run tuckvyn")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "invalid JSON ({error}): {}\nstderr: {}",
            stdout(output),
            stderr(output)
        )
    })
}

fn current_platform() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

/// An absolute executable path that does not exist on disk: `install` only
/// validates and records it, it never launches the registered executable.
fn fake_exe() -> &'static str {
    if cfg!(windows) {
        r"C:\Program Files\Tuckvyn & Co\中文\tuckvyn.exe"
    } else {
        "/opt/Tuckvyn & Co/tuckvyn"
    }
}

/// Throwaway `--root` prefix. On Windows it is a fresh subkey of
/// `HKCU\Software`; the guard deletes it with `reg.exe` on drop so a failed
/// test cannot leave the probe key behind.
struct ProbeRoot {
    root: String,
    #[cfg(not(windows))]
    _dir: tempfile::TempDir,
}

impl ProbeRoot {
    fn new() -> Self {
        #[cfg(windows)]
        {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            Self {
                root: format!("Software\\TuckvynShellProbe_{}_{nanos}", std::process::id()),
            }
        }
        #[cfg(not(windows))]
        {
            let dir = tempfile::tempdir().expect("tempdir");
            Self {
                root: dir.path().to_string_lossy().into_owned(),
                _dir: dir,
            }
        }
    }

    fn as_str(&self) -> &str {
        &self.root
    }

    #[cfg(windows)]
    fn registry_key_exists(&self) -> bool {
        Command::new("reg")
            .args(["query", &format!("HKCU\\{}", self.root)])
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    }
}

impl Drop for ProbeRoot {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            let _ = Command::new("reg")
                .args(["delete", &format!("HKCU\\{}", self.root), "/f"])
                .output();
        }
    }
}

fn entry_names(list_json: &Value) -> Vec<String> {
    list_json["entries"]
        .as_array()
        .expect("entries array")
        .iter()
        .map(|entry| entry["name"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// Creates `dir/<payload_name>` and a ZIP archive `dir/<archive_name>`
/// containing it as a top-level entry.
fn make_archive(dir: &Path, archive_name: &str, payload_name: &str, payload: &[u8]) -> PathBuf {
    let source_dir = dir.join("_source");
    fs::create_dir_all(&source_dir).unwrap();
    let source = source_dir.join(payload_name);
    fs::write(&source, payload).unwrap();
    let archive = dir.join(archive_name);
    let output = Command::new(binary())
        .arg("create")
        .arg("--format")
        .arg("zip")
        .arg("--output")
        .arg(&archive)
        .arg("--")
        .arg(&source)
        .output()
        .expect("run tuckvyn create");
    assert!(
        output.status.success(),
        "create failed: {}{}",
        stdout(&output),
        stderr(&output)
    );
    archive
}

#[test]
fn shell_install_status_uninstall_round_trip() {
    let _serial = serial();
    let probe = ProbeRoot::new();
    let root = probe.as_str();
    let platform = current_platform();

    // Before install: nothing is present.
    let output = tuckvyn(&["shell", "status", "--root", root, "--json"]);
    assert!(
        output.status.success(),
        "status failed: {}",
        stderr(&output)
    );
    let report = json(&output);
    assert_eq!(report["platform"], platform);
    assert_eq!(report["installed"], false);
    assert_eq!(report["partial"], false);
    assert_eq!(report["exe"], Value::Null);
    assert!(!report["entries"].as_array().unwrap().is_empty());
    assert!(
        report["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|entry| entry["present"] == false)
    );

    // Install with an explicit executable.
    let output = tuckvyn(&[
        "shell",
        "install",
        "--root",
        root,
        "--exe",
        fake_exe(),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "install failed: {}",
        stderr(&output)
    );
    let report = json(&output);
    assert_eq!(report["platform"], platform);
    assert_eq!(report["exe"], fake_exe());
    assert_eq!(report["installed"], true);
    let entries = report["entries"].as_u64().expect("entries count");
    assert!(entries > 0, "install reports no entries: {report}");
    assert_eq!(
        report["changed"], entries,
        "fresh install must write every entry"
    );
    #[cfg(windows)]
    assert_eq!(report["root"], root);

    // Installing again is idempotent.
    let output = tuckvyn(&[
        "shell",
        "install",
        "--root",
        root,
        "--exe",
        fake_exe(),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "second install failed: {}",
        stderr(&output)
    );
    let report = json(&output);
    assert_eq!(report["installed"], true);
    assert_eq!(
        report["changed"], 0,
        "second install must not change anything"
    );

    // Status reports the installed state with the recorded executable.
    let output = tuckvyn(&["shell", "status", "--root", root, "--json"]);
    assert!(
        output.status.success(),
        "status failed: {}",
        stderr(&output)
    );
    let report = json(&output);
    assert_eq!(report["installed"], true);
    assert_eq!(report["partial"], true);
    assert_eq!(report["exe"], fake_exe());
    assert_eq!(report["issues"], serde_json::json!([]));
    assert!(
        report["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|entry| entry["present"] == true && entry["matches"] == true)
    );

    // Text mode shows the same state.
    let output = tuckvyn(&["shell", "status", "--root", root]);
    assert!(output.status.success());
    assert!(
        stdout(&output).contains("shell integration (windows), root Software\\TuckvynShellProbe_")
            || stdout(&output).contains("shell integration (linux)")
            || stdout(&output).contains("shell integration (macos)"),
        "unexpected status text: {}",
        stdout(&output)
    );
    assert!(stdout(&output).contains(": installed"));

    // Uninstall removes everything and reports a clean result.
    let output = tuckvyn(&["shell", "uninstall", "--root", root, "--json"]);
    assert!(
        output.status.success(),
        "uninstall failed: {}",
        stderr(&output)
    );
    let report = json(&output);
    assert_eq!(report["clean"], true, "uninstall left entries: {report}");
    assert_eq!(report["remaining"], serde_json::json!([]));
    assert!(report["removed"].as_u64().unwrap() > 0);
    #[cfg(windows)]
    {
        assert!(
            !probe.registry_key_exists(),
            "probe root key was not pruned"
        );
        // The production parent key is never touched.
        assert!(
            Command::new("reg")
                .args(["query", r"HKCU\Software\Classes"])
                .output()
                .unwrap()
                .status
                .success()
        );
    }

    // Status after uninstall is clean.
    let output = tuckvyn(&["shell", "status", "--root", root, "--json"]);
    assert!(output.status.success());
    let report = json(&output);
    assert_eq!(report["installed"], false);
    assert_eq!(report["partial"], false);
    assert_eq!(report["exe"], Value::Null);
    assert!(
        report["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|entry| entry["present"] == false)
    );

    // Uninstalling again is a no-op.
    let output = tuckvyn(&["shell", "uninstall", "--root", root, "--json"]);
    assert!(
        output.status.success(),
        "second uninstall failed: {}",
        stderr(&output)
    );
    let report = json(&output);
    assert_eq!(report["clean"], true);
    assert_eq!(report["removed"], 0);
}

#[test]
fn shell_install_defaults_to_the_running_tuckvyn_executable() {
    let _serial = serial();
    let probe = ProbeRoot::new();
    let root = probe.as_str();
    let output = tuckvyn(&["shell", "install", "--root", root, "--json"]);
    assert!(
        output.status.success(),
        "install failed: {}",
        stderr(&output)
    );
    let report = json(&output);
    let exe = report["exe"].as_str().expect("exe in report").to_string();
    let expected_name = if cfg!(windows) {
        "tuckvyn.exe"
    } else {
        "tuckvyn"
    };
    assert_eq!(
        Path::new(&exe).file_name().and_then(|name| name.to_str()),
        Some(expected_name),
        "install must record the running tuckvyn executable, got {exe}"
    );
    assert!(
        Path::new(&exe).is_absolute(),
        "recorded exe must be absolute: {exe}"
    );

    let output = tuckvyn(&["shell", "status", "--root", root, "--json"]);
    assert!(output.status.success());
    assert_eq!(json(&output)["exe"], exe);

    let output = tuckvyn(&["shell", "uninstall", "--root", root]);
    assert!(
        output.status.success(),
        "uninstall failed: {}",
        stderr(&output)
    );
}

#[test]
fn shell_install_rejects_relative_exe_and_foreign_roots() {
    let _serial = serial();
    let probe = ProbeRoot::new();
    let root = probe.as_str();
    let output = tuckvyn(&[
        "shell",
        "install",
        "--root",
        root,
        "--exe",
        "relative/tuckvyn.exe",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("must be absolute"),
        "unexpected error: {}",
        stderr(&output)
    );
    // Nothing was written by the rejected install.
    let output = tuckvyn(&["shell", "status", "--root", root, "--json"]);
    assert_eq!(json(&output)["installed"], false);

    #[cfg(windows)]
    {
        for bad in [
            r"HKLM\Software\Classes",
            r"Software\..\Evil",
            r"Software\Classes\..\Evil",
        ] {
            let output = tuckvyn(&["shell", "install", "--root", bad, "--exe", fake_exe()]);
            assert_eq!(output.status.code(), Some(1), "root {bad} must be rejected");
            assert!(
                stderr(&output).contains("E_SHELL"),
                "stderr: {}",
                stderr(&output)
            );
        }
    }

    let output = tuckvyn(&["shell", "status", "--platform", "plan9", "--root", root]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("unknown platform"));
}

#[test]
fn shell_run_extract_here_extracts_next_to_the_archive() {
    let _serial = serial();
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("My Work & Co 中文");
    fs::create_dir_all(&work).unwrap();
    let payload_name = "payload 1&2 'quoted' $(x) 中文.txt";
    let payload = b"extract-here payload\n";
    let archive = make_archive(&work, "pack & go 中文's.zip", payload_name, payload);

    let output = tuckvyn(&["shell", "run", "extract-here", archive.to_str().unwrap()]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "extract-here failed: {}{}",
        stdout(&output),
        stderr(&output)
    );
    assert_eq!(fs::read(work.join(payload_name)).unwrap(), payload);
}

#[test]
fn shell_run_extract_smart_extracts_into_a_folder_next_to_the_archive() {
    let _serial = serial();
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("smart work 中文");
    fs::create_dir_all(&work).unwrap();
    let payload_name = "smart payload 1&2.txt";
    let payload = b"extract-smart payload\n";
    let archive = make_archive(&work, "pack 中文&x.zip", payload_name, payload);

    let output = tuckvyn(&["shell", "run", "extract-smart", archive.to_str().unwrap()]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "extract-smart failed: {}{}",
        stdout(&output),
        stderr(&output)
    );
    let target = work.join("pack 中文&x").join(payload_name);
    assert!(
        target.exists(),
        "smart extraction should land in {}",
        target.display()
    );
    assert_eq!(fs::read(&target).unwrap(), payload);
    // Nothing leaked next to the archive.
    assert!(!work.join(payload_name).exists());
}

#[test]
fn shell_run_extract_smart_keeps_a_shared_top_level_directory() {
    let _serial = serial();
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("smart shared 中文");
    fs::create_dir_all(&work).unwrap();
    // Keep the source tree outside the extraction base: a shared top-level
    // directory is extracted straight into the archive folder, so the source
    // must not already live there.
    let staging = dir.path().join("staging");
    let bundle = staging.join("bundle");
    fs::create_dir_all(&bundle).unwrap();
    fs::write(bundle.join("inner.txt"), b"inner payload\n").unwrap();
    let archive = work.join("packed archive.zip");
    let output = Command::new(binary())
        .arg("create")
        .arg("--format")
        .arg("zip")
        .arg("--output")
        .arg(&archive)
        .arg("--")
        .arg(&bundle)
        .output()
        .expect("run tuckvyn create");
    assert!(
        output.status.success(),
        "create failed: {}{}",
        stdout(&output),
        stderr(&output)
    );

    let output = tuckvyn(&["shell", "run", "extract-smart", archive.to_str().unwrap()]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "extract-smart failed: {}{}",
        stdout(&output),
        stderr(&output)
    );
    // Real `extract --smart` (task-37): when every entry lives under one shared
    // top-level directory `bundle/`, the archive lands directly in the archive
    // folder — `<work>/bundle/inner.txt` — and never under an extra
    // `<work>/packed archive/bundle/` level (which the pre-task-37 fallback
    // would have produced).
    let target = work.join("bundle").join("inner.txt");
    assert!(
        target.exists(),
        "shared top-level directory should land directly in {}",
        work.display()
    );
    assert_eq!(fs::read(&target).unwrap(), b"inner payload\n");
    assert!(
        !work.join("packed archive").exists(),
        "smart extraction must not nest under the archive stem"
    );
}

#[test]
fn shell_run_open_lists_the_archive() {
    let _serial = serial();
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("open work");
    fs::create_dir_all(&work).unwrap();
    let payload_name = "opened entry.txt";
    let archive = make_archive(&work, "open me.zip", payload_name, b"open payload");

    let output = tuckvyn(&["shell", "run", "open", archive.to_str().unwrap()]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "open failed: {}{}",
        stdout(&output),
        stderr(&output)
    );
    assert!(
        stdout(&output).contains(payload_name),
        "browse output should list the entry: {}",
        stdout(&output)
    );
}

#[test]
fn shell_run_compress_zip_single_selection_creates_an_archive() {
    let _serial = serial();
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("My Work & Co 中文");
    fs::create_dir_all(&work).unwrap();
    let file = work.join("one file.txt");
    fs::write(&file, b"one").unwrap();
    let untouched = work.join("two & 中文.txt");
    fs::write(&untouched, b"two").unwrap();

    let output = tuckvyn(&["shell", "run", "compress-zip", file.to_str().unwrap()]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "compress-zip failed: {}{}",
        stdout(&output),
        stderr(&output)
    );
    let archive = work.join("one file.zip");
    assert!(archive.exists(), "expected archive {}", archive.display());
    let list = tuckvyn(&["list", archive.to_str().unwrap(), "--json"]);
    assert!(list.status.success(), "list failed: {}", stderr(&list));
    let names = entry_names(&json(&list));
    assert_eq!(names, vec!["one file.txt".to_string()]);
}

#[test]
fn shell_run_compress_zip_aggregates_concurrent_selections() {
    let _serial = serial();
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("photos & 中文");
    fs::create_dir_all(&work).unwrap();
    let names = ["a.txt", "b c.txt", "d & e.txt"];
    for name in names {
        fs::write(work.join(name), name.as_bytes()).unwrap();
    }

    // Explorer starts one process per selected item for classic verbs.
    let mut children: Vec<Child> = names
        .iter()
        .map(|name| {
            Command::new(binary())
                .args([
                    OsStr::new("shell"),
                    OsStr::new("run"),
                    OsStr::new("compress-zip"),
                    work.join(name).as_os_str(),
                ])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .expect("spawn tuckvyn")
        })
        .collect();
    let mut outputs = Vec::new();
    for child in children.drain(..) {
        let output = child.wait_with_output().expect("wait tuckvyn");
        assert_eq!(
            output.status.code(),
            Some(0),
            "compress-zip failed: {}{}",
            stdout(&output),
            stderr(&output)
        );
        outputs.push(output);
    }

    let archive = work.join("photos & 中文.zip");
    assert!(
        archive.exists(),
        "expected aggregated archive {}; folder now contains {:?}",
        archive.display(),
        fs::read_dir(&work)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name())
            .collect::<Vec<_>>()
    );
    let list = tuckvyn(&["list", archive.to_str().unwrap(), "--json"]);
    assert!(list.status.success(), "list failed: {}", stderr(&list));
    let mut listed = entry_names(&json(&list));
    listed.sort();
    let mut expected: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    expected.sort();
    assert_eq!(
        listed, expected,
        "every selected item must be in the archive"
    );
}

#[test]
fn shell_run_rejects_unknown_verbs_and_missing_paths() {
    let _serial = serial();
    let output = tuckvyn(&["shell", "run", "explode", "x.zip"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("unknown shell verb 'explode'"),
        "stderr: {}",
        stderr(&output)
    );

    let output = tuckvyn(&["shell", "run", "extract-here"]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "missing path must be a usage error"
    );
    assert!(stderr(&output).contains("PATH"));
}
