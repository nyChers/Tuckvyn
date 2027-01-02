//! End-to-end test against the real example plugin in
//! `plugins/sample-tar-lister/`.
//!
//! The test needs the compiled example executable. Pass its path in the
//! `TUCKUYN_SAMPLE_PLUGIN_BIN` environment variable, for example:
//!
//! ```sh
//! cargo build --release --manifest-path plugins/sample-tar-lister/Cargo.toml
//! TUCKUYN_SAMPLE_PLUGIN_BIN=plugins/sample-tar-lister/target/release/sample-tar-lister \
//!     cargo test -p tuckvyn-plugin --test sample_plugin_e2e -- --nocapture
//! ```
//!
//! Without the variable the test prints a `SKIP` line with the reason and
//! passes without exercising the plugin.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use tuckvyn_plugin::{PluginError, PluginPaths, PluginRegistry, PluginRuntime};

const SAMPLE_ID: &str = "sample-tar-lister";

fn sample_bin() -> Option<PathBuf> {
    match env::var_os("TUCKUYN_SAMPLE_PLUGIN_BIN") {
        Some(value) if !value.is_empty() => {
            let path = PathBuf::from(value);
            if path.is_file() {
                Some(path)
            } else {
                eprintln!(
                    "SKIP sample plugin e2e: TUCKUYN_SAMPLE_PLUGIN_BIN points to '{}' which is not a file",
                    path.display()
                );
                None
            }
        }
        _ => {
            eprintln!(
                "SKIP sample plugin e2e: set TUCKUYN_SAMPLE_PLUGIN_BIN to the built sample-tar-lister executable to run this test"
            );
            None
        }
    }
}

fn write_octal(field: &mut [u8], value: u64) {
    let width = field.len() - 1;
    let text = format!("{value:0width$o}");
    field[..width].copy_from_slice(text.as_bytes());
    field[width] = 0;
}

fn tar_header(name: &str, size: usize, typeflag: u8, mtime: u64) -> [u8; 512] {
    let mut header = [0u8; 512];
    let name = name.as_bytes();
    assert!(name.len() < 100, "test entry name too long");
    header[..name.len()].copy_from_slice(name);
    write_octal(&mut header[100..108], 0o644);
    write_octal(&mut header[124..136], size as u64);
    write_octal(&mut header[136..148], mtime);
    header[148..156].fill(b' ');
    header[156] = typeflag;
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    let checksum: u64 = header.iter().map(|&byte| u64::from(byte)).sum();
    let text = format!("{checksum:06o}\0 ");
    header[148..156].copy_from_slice(text.as_bytes());
    header
}

/// Build a small plain TAR archive with a directory and two files.
fn build_tar() -> Vec<u8> {
    let mut tar = Vec::new();
    let mut push = |name: &str, typeflag: u8, data: &[u8]| {
        tar.extend_from_slice(&tar_header(name, data.len(), typeflag, 1_700_000_000));
        tar.extend_from_slice(data);
        let padding = (512 - data.len() % 512) % 512;
        tar.extend(std::iter::repeat_n(0u8, padding));
    };
    push("dir/", b'5', b"");
    push("dir/hello.txt", b'0', b"hello");
    push("root.txt", b'0', b"root data");
    tar.extend_from_slice(&[0u8; 1024]);
    tar
}

#[test]
fn sample_plugin_lists_reads_and_extracts_a_tar_archive() {
    let Some(bin) = sample_bin() else {
        return;
    };

    let temp = tempfile::tempdir().unwrap();
    let plugin_dir = temp.path().join("plugins").join(SAMPLE_ID);
    fs::create_dir_all(&plugin_dir).unwrap();

    // Install the real manifest and the compiled example executable side by side.
    let manifest_source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins")
        .join(SAMPLE_ID)
        .join("plugin.toml");
    fs::copy(&manifest_source, plugin_dir.join("plugin.toml"))
        .unwrap_or_else(|error| panic!("copy {}: {error}", manifest_source.display()));
    let entry_name = format!("{SAMPLE_ID}{}", env::consts::EXE_SUFFIX);
    fs::copy(&bin, plugin_dir.join(&entry_name)).unwrap();

    let mut registry = PluginRegistry::load(PluginPaths::for_root(temp.path())).unwrap();
    assert!(
        registry.errors().is_empty(),
        "sample plugin must be discovered cleanly: {:?}",
        registry.errors()
    );

    let info = registry
        .list()
        .into_iter()
        .find(|info| info.id == SAMPLE_ID)
        .expect("sample plugin listed");
    assert_eq!(info.name, "Sample TAR Lister");
    assert_eq!(info.version, "0.1.0");
    assert_eq!(info.kind, "archive");
    assert_eq!(info.capabilities, "read,list,extract");
    assert!(info.abi_ok, "sample plugin declares ABI 1");
    assert!(!info.enabled, "external plugins are disabled until enabled");
    assert!(info.source.starts_with("user:"), "{}", info.source);

    // Disabled plugins are refused before any process is started.
    let error = registry
        .test(SAMPLE_ID, None)
        .expect_err("disabled by default");
    assert_eq!(error.code(), "E_PLUGIN_DISABLED", "{error}");

    registry.set_enabled(SAMPLE_ID, true).unwrap();
    assert!(
        temp.path().join("plugins.json").is_file(),
        "enable persists config"
    );

    // Handshake (no archive) and probe (with an archive).
    let report = registry.test(SAMPLE_ID, None).unwrap();
    assert!(report.ok, "{report:?}");
    assert_eq!(report.message, "handshake succeeded");

    let tar = temp.path().join("sample.tar");
    fs::write(&tar, build_tar()).unwrap();
    let report = registry.test(SAMPLE_ID, Some(&tar)).unwrap();
    assert!(report.ok, "{report:?}");
    assert_eq!(report.message, "probe succeeded (format: tar)");

    let plain = temp.path().join("notes.txt");
    fs::write(&plain, b"this is not a tar archive, just plain text").unwrap();
    let report = registry.test(SAMPLE_ID, Some(&plain)).unwrap();
    assert!(report.ok, "{report:?}");
    assert_eq!(
        report.message,
        "probe succeeded (plugin did not recognise the archive format)"
    );

    let plugin = registry
        .external(SAMPLE_ID)
        .expect("external plugin handle");
    let runtime = PluginRuntime::default();

    // list
    let entries = plugin.list(&tar, &runtime).unwrap();
    let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
    assert_eq!(paths, vec!["dir", "dir/hello.txt", "root.txt"]);
    assert!(entries[0].is_dir);
    assert!(!entries[1].is_dir);
    assert_eq!(entries[1].size, Some(5));
    assert_eq!(entries[1].modified, Some(1_700_000_000));
    assert_eq!(entries[2].size, Some(9));

    // read writes the entry's bytes to `dest`.
    let dest = temp.path().join("out").join("nested").join("hello.txt");
    let written = plugin.read(&tar, "dir/hello.txt", &dest, &runtime).unwrap();
    assert_eq!(written, 5);
    assert_eq!(fs::read(&dest).unwrap(), b"hello");

    // A missing entry is a plugin-reported failure, not a protocol error.
    let missing = plugin
        .read(
            &tar,
            "does-not-exist.txt",
            &temp.path().join("out").join("missing"),
            &runtime,
        )
        .expect_err("missing entry must fail");
    match &missing {
        PluginError::Failed { id, code, message } => {
            assert_eq!(id, SAMPLE_ID);
            assert_eq!(code, "E_SAMPLE_ENTRY_NOT_FOUND");
            assert!(message.contains("does-not-exist.txt"), "{message}");
        }
        other => panic!("unexpected error: {other:?}"),
    }
    assert_eq!(missing.code(), "E_PLUGIN_FAILED");

    // extract writes every file below `dest`.
    let extract_dir = temp.path().join("extracted");
    let outcome = plugin.extract(&tar, &extract_dir, &runtime).unwrap();
    assert_eq!(outcome.files, Some(2));
    assert_eq!(outcome.bytes, Some(14));
    assert_eq!(
        fs::read(extract_dir.join("dir").join("hello.txt")).unwrap(),
        b"hello"
    );
    assert_eq!(
        fs::read(extract_dir.join("root.txt")).unwrap(),
        b"root data"
    );
}
