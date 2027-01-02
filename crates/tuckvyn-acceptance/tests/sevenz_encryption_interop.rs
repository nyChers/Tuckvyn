//! 7z AES-256 interoperability regression tests (task-34).
//!
//! The bug fixed in task-34 was that Tuckvyn passed the UTF-8 bytes of the CLI
//! password straight into the 7z AES key derivation, while 7-Zip, Bandizip and
//! the 7z format itself derive the key from UTF-16LE. Archives written by
//! Tuckvyn therefore could not be opened by external tools and vice versa.
//!
//! These tests drive the real CLI and cover what is visible without external
//! tools installed: ASCII and non-ASCII (Unicode) passphrases, LZMA2 and store
//! (`copy`) methods, Unicode entry names, an empty file, an empty directory and
//! nested directories, plus wrong-password rejection. External-tool
//! cross-checks against 7-Zip and Bandizip live in
//! `scripts/interop-external.ps1` (E9–E14) and are replayed by
//! `external_interop.rs`.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use common::{CliOutput, cli};
use serde_json::Value;

const ASCII_PASSWORD: &str = "secret123";
const UNICODE_PASSWORD: &str = "密码π-Interop!";
const WRONG_PASSWORD: &str = "wrong-password-7z";

const ITEMS: &[&str] = &[
    "hello.txt",
    "unicode-你好-世界.txt",
    "empty.txt",
    "nested",
    "empty-dir",
];

fn scratch_root(tag: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sevenz-aes-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create scratch root");
    root
}

fn run_in(dir: &Path, args: &[&str]) -> CliOutput {
    let out = cli(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .expect("spawn tuckvyn CLI");
    CliOutput {
        status: out.status.code(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn write_source(root: &Path) {
    fs::create_dir_all(root.join("nested").join("子目录")).expect("nested dir");
    fs::create_dir_all(root.join("empty-dir")).expect("empty dir");
    fs::write(root.join("hello.txt"), b"hello 7z aes\n").expect("hello.txt");
    fs::write(
        root.join("unicode-你好-世界.txt"),
        "Unicode 内容 π\n".as_bytes(),
    )
    .expect("unicode file");
    fs::write(root.join("empty.txt"), b"").expect("empty.txt");
    fs::write(
        root.join("nested").join("子目录").join("deep.txt"),
        b"deep payload\n",
    )
    .expect("deep.txt");
}

/// Relative path -> (is_dir, bytes) for every file and directory under `root`.
fn collect_tree(root: &Path) -> BTreeMap<String, (bool, Vec<u8>)> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, (bool, Vec<u8>)>) {
        for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
        {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            let rel = path
                .strip_prefix(base)
                .expect("strip prefix")
                .to_string_lossy()
                .replace('\\', "/");
            if entry.file_type().expect("file type").is_dir() {
                out.insert(rel.clone(), (true, Vec::new()));
                walk(base, &path, out);
            } else {
                let bytes =
                    fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
                out.insert(rel, (false, bytes));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn normalized_archive_name(name: &str) -> String {
    name.replace('\\', "/").trim_matches('/').to_string()
}

fn run_roundtrip(tag: &str, method: &str, password: &str) {
    let root = scratch_root(tag);
    let src = root.join("src");
    let archive = root.join("out").join(format!("{tag}.7z"));
    let extract_dir = root.join("extract");
    fs::create_dir_all(&src).expect("src dir");
    fs::create_dir_all(archive.parent().expect("archive parent")).expect("out dir");
    fs::create_dir_all(&extract_dir).expect("extract dir");
    write_source(&src);
    let expected = collect_tree(&src);

    let archive_s = archive.to_string_lossy().into_owned();
    let password_arg = format!("--password={password}");

    // --- create ---
    let mut create_args: Vec<&str> = vec!["create"];
    create_args.extend_from_slice(ITEMS);
    create_args.extend_from_slice(&[
        "-f",
        "7z",
        "--method",
        method,
        "-o",
        &archive_s,
        "--overwrite",
        "--json",
        &password_arg,
    ]);
    let created = run_in(&src, &create_args);
    assert!(
        created.success() && archive.is_file(),
        "create 7z AES failed (tag={tag}, method={method}): {}",
        created.describe()
    );
    let created_json: Value = serde_json::from_str(created.stdout.trim())
        .unwrap_or_else(|e| panic!("create JSON ({e}): {}", created.describe()));
    assert_eq!(
        created_json.get("format").and_then(Value::as_str),
        Some("7z"),
        "create summary format: {}",
        created.describe()
    );
    assert_eq!(
        created_json.get("entries").and_then(Value::as_u64),
        Some(expected.len() as u64),
        "create summary entries: {}",
        created.describe()
    );

    // --- list with the right password ---
    let listed = run_in(&root, &["list", &archive_s, "--json", &password_arg]);
    assert!(
        listed.success(),
        "list 7z AES failed (tag={tag}): {}",
        listed.describe()
    );
    let list_json: Value = serde_json::from_str(listed.stdout.trim())
        .unwrap_or_else(|e| panic!("list JSON ({e}): {}", listed.describe()));
    let entries = list_json
        .get("entries")
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("list JSON has no entries: {}", listed.describe()));
    let by_name: BTreeMap<String, &Value> = entries
        .iter()
        .map(|e| {
            (
                normalized_archive_name(e.get("name").and_then(Value::as_str).unwrap_or("")),
                e,
            )
        })
        .collect();
    for (rel, (is_dir, _)) in &expected {
        let entry = by_name.get(rel).unwrap_or_else(|| {
            panic!(
                "list missing entry {rel:?} (tag={tag}); entries={:?}",
                by_name.keys().collect::<Vec<_>>()
            )
        });
        if !is_dir {
            assert_eq!(
                entry.get("encrypted").and_then(Value::as_str),
                Some("AES-256"),
                "entry {rel:?} should report AES-256 encryption: {entry:?}"
            );
        }
    }

    // --- test with the right password ---
    let tested = run_in(&root, &["test", &archive_s, "--json", &password_arg]);
    assert!(
        tested.success(),
        "test 7z AES failed (tag={tag}): {}",
        tested.describe()
    );
    let test_json: Value = serde_json::from_str(tested.stdout.trim())
        .unwrap_or_else(|e| panic!("test JSON ({e}): {}", tested.describe()));
    assert_eq!(
        test_json.get("ok").and_then(Value::as_bool),
        Some(true),
        "test ok: {}",
        tested.describe()
    );
    assert_eq!(
        test_json.get("bytes_verified").and_then(Value::as_u64),
        Some(
            expected
                .values()
                .filter(|(is_dir, _)| !is_dir)
                .map(|(_, b)| b.len() as u64)
                .sum::<u64>()
        ),
        "test should verify every payload byte: {}",
        tested.describe()
    );

    // --- test with the wrong password must be rejected ---
    let wrong = format!("--password={WRONG_PASSWORD}");
    let rejected = run_in(&root, &["test", &archive_s, "--json", &wrong]);
    let rejected_text = format!("{}\n{}", rejected.stdout, rejected.stderr);
    assert!(
        matches!(rejected.status, Some(1) | Some(3)) && rejected_text.contains("E_WRONG_PASSWORD"),
        "wrong password must be rejected with E_WRONG_PASSWORD: {}",
        rejected.describe()
    );

    // --- extract with the right password and compare the full tree ---
    let extracted = run_in(
        &root,
        &[
            "extract",
            &archive_s,
            "-C",
            &extract_dir.to_string_lossy(),
            "--json",
            &password_arg,
        ],
    );
    assert!(
        extracted.success(),
        "extract 7z AES failed (tag={tag}): {}",
        extracted.describe()
    );
    let actual = collect_tree(&extract_dir);
    assert_eq!(
        actual, expected,
        "extracted tree differs from source (tag={tag}, method={method})"
    );

    // --- extract with the wrong password must not produce files ---
    let wrong_dir = root.join("wrong-extract");
    fs::create_dir_all(&wrong_dir).expect("wrong dir");
    let denied = run_in(
        &root,
        &[
            "extract",
            &archive_s,
            "-C",
            &wrong_dir.to_string_lossy(),
            "--json",
            &wrong,
        ],
    );
    let denied_text = format!("{}\n{}", denied.stdout, denied.stderr);
    assert!(
        matches!(denied.status, Some(1) | Some(3)) && denied_text.contains("E_WRONG_PASSWORD"),
        "wrong-password extract must be rejected with E_WRONG_PASSWORD: {}",
        denied.describe()
    );
    let leaked_files: Vec<String> = collect_tree(&wrong_dir)
        .into_iter()
        .filter(|(_, (is_dir, _))| !*is_dir)
        .map(|(rel, _)| rel)
        .collect();
    assert!(
        leaked_files.is_empty(),
        "wrong-password extract left files behind: {leaked_files:?} (empty directories may exist before CRC verification)"
    );
}

#[test]
fn tuckvyn_7z_aes_lzma2_ascii_and_unicode_roundtrip() {
    run_roundtrip("lzma2-ascii", "lzma2", ASCII_PASSWORD);
    run_roundtrip("lzma2-unicode", "lzma2", UNICODE_PASSWORD);
}

#[test]
fn tuckvyn_7z_aes_store_ascii_and_unicode_roundtrip() {
    run_roundtrip("store-ascii", "copy", ASCII_PASSWORD);
    run_roundtrip("store-unicode", "copy", UNICODE_PASSWORD);
}

/// Tampered ciphertext cannot be distinguished from a wrong password (7-Zip
/// reports "Wrong password?" for both), so either E_WRONG_PASSWORD or
/// E_CORRUPT_ARCHIVE is acceptable here. What must never happen is a successful
/// exit or plaintext files being written. This is recorded as a known
/// limitation in the interop report and ADR.
#[test]
fn tampered_encrypted_store_7z_is_rejected_without_plaintext() {
    let root = scratch_root("tampered-store");
    let src = root.join("src");
    let out_dir = root.join("out");
    let extract_dir = root.join("extract");
    fs::create_dir_all(&src).expect("src dir");
    fs::create_dir_all(&out_dir).expect("out dir");
    fs::create_dir_all(&extract_dir).expect("extract dir");
    let payload: Vec<u8> = (0..8192u32).map(|i| ((i * 37 + 11) % 251) as u8).collect();
    fs::write(src.join("big.bin"), &payload).expect("big.bin");
    let archive = out_dir.join("tampered.7z");
    let archive_s = archive.to_string_lossy().into_owned();
    let created = run_in(
        &src,
        &[
            "create",
            "big.bin",
            "-f",
            "7z",
            "--method",
            "store",
            "-o",
            &archive_s,
            "--overwrite",
            "--json",
            "--password=secret123",
        ],
    );
    assert!(
        created.success() && archive.is_file(),
        "create store 7z AES failed: {}",
        created.describe()
    );
    let mut bytes = fs::read(&archive).expect("read archive");
    assert!(
        bytes.len() > 1056,
        "archive unexpectedly small ({} bytes)",
        bytes.len()
    );
    // The 8 KiB store payload starts right after the 32-byte signature header;
    // flipping 32 bytes well inside it tampers the ciphertext.
    for b in &mut bytes[1024..1056] {
        *b ^= 0xFF;
    }
    fs::write(&archive, &bytes).expect("write tampered archive");

    let tested = run_in(
        &root,
        &["test", &archive_s, "--json", "--password=secret123"],
    );
    let test_text = format!("{}\n{}", tested.stdout, tested.stderr);
    assert!(
        matches!(tested.status, Some(1) | Some(3))
            && (test_text.contains("E_WRONG_PASSWORD") || test_text.contains("E_CORRUPT_ARCHIVE")),
        "tampered ciphertext must be rejected: {}",
        tested.describe()
    );

    let extracted = run_in(
        &root,
        &[
            "extract",
            &archive_s,
            "-C",
            &extract_dir.to_string_lossy(),
            "--json",
            "--password=secret123",
        ],
    );
    let extract_text = format!("{}\n{}", extracted.stdout, extracted.stderr);
    assert!(
        matches!(extracted.status, Some(1) | Some(3))
            && (extract_text.contains("E_WRONG_PASSWORD")
                || extract_text.contains("E_CORRUPT_ARCHIVE")),
        "tampered ciphertext extract must be rejected: {}",
        extracted.describe()
    );
    let leaked: Vec<String> = collect_tree(&extract_dir)
        .into_iter()
        .filter(|(_, (is_dir, _))| !*is_dir)
        .map(|(rel, _)| rel)
        .collect();
    assert!(
        leaked.is_empty(),
        "tampered extract leaked plaintext files: {leaked:?}"
    );
}
