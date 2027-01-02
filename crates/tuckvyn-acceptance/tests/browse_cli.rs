//! task-33: archive browsing acceptance (`tuckvyn browse` / `tuckvyn cat`).
//!
//! Everything here drives the real CLI binary named by `TUCKVYN_CLI_BIN`, the
//! same convention as `cli_smoke.rs`: the acceptance script builds one variant
//! (default "hp" or `--no-default-features --features mode-rust`) and points
//! `TUCKVYN_CLI_BIN` at it. The first check in every test verifies that the
//! binary's reported codec mode matches the variant this test binary was
//! compiled for, so an hp CLI can never mask a mode-rust failure or vice versa.
//!
//! Archives are built with the product CLI's own `create` (see the report's
//! "语义说明": the acceptance crate has no in-process archive writer for tests
//! and task-33 deliberately adds no new dependencies or lockfile changes); the
//! hostile-name archives are written byte by byte with `common::zipgen` so the
//! raw names reach the product exactly as an attacker would supply them.
//!
//! Covered:
//!   * browse: JSON shape/order (directories before files, name ascending),
//!     plain-text listing, `--path` forms (plain, `/unicode/`, parent clamp),
//!     empty directory, unknown directory / file-as-directory errors.
//!   * cat: explicit `-o` (nested parents created), default landing in the
//!     working directory, stdout `-o -` with exact raw bytes, `--limit`
//!     overflow and exact boundary, `--overwrite` conflict/replace, missing
//!     entry and directory entry errors, no partial/temp files.
//!   * encrypted ZIP and 7z: browse metadata without a password, browse/cat
//!     with `--password`, `--password-stdin`, `TUCKUYN_PASSWORD`; cat without
//!     a password (`E_PASSWORD_REQUIRED`), wrong password
//!     (`E_WRONG_PASSWORD`), and the password never appearing on stdout or
//!     stderr. TAR.GZ has no encryption capability (explicit SKIP with reason).
//!   * missing, garbage and truncated archives: stable `E_IO` /
//!     `E_CORRUPT_ARCHIVE` codes and no output file.
//!   * hostile entry names (`../evil.txt`, `sub/../../escape.txt`, `/etc/passwd`,
//!     `..\evil.txt`) and hostile request spellings: browse shows only the
//!     normalized archive-internal names, `cat` request forms are normalized
//!     before lookup, disk writes stay inside the requested output path / cwd
//!     and use the entry basename, and `extract` strictly rejects the entries
//!     (exit 3, `E_SECURITY_PATH_TRAVERSAL`, zero bytes written).

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

use common::zipgen::{Entry, build_zip};
use common::*;
use tuckvyn_core::FormatId;

// --- fixture payloads -------------------------------------------------------

const HELLO_BODY: &[u8] = b"hello from browse acceptance\n";
const EMPTY_BODY: &[u8] = b"";
const UNICODE_PATH: &str = "unicode/说明.txt";
const UNICODE_BODY: &str = "你好，Tuckvyn\n";
const CAFE_PATH: &str = "unicode/café-über.txt";
const CAFE_BODY: &[u8] = b"caf\xc3\xa9 au lait\n";
const NESTED_A_PATH: &str = "nested/a.txt";
const NESTED_A_BODY: &[u8] = b"nested a\n";
const BIN_PATH: &str = "nested/sub/b.bin";
const BIN_LEN: usize = 4096;
const SOURCE_NAMES: [&str; 5] = ["hello.txt", "empty.txt", "unicode", "nested", "empty-dir"];
const FORMATS: [(&str, FormatId); 3] = [
    ("zip", FormatId::Zip),
    ("tar.gz", FormatId::TarGz),
    ("7z", FormatId::SevenZ),
];

/// Every byte value 0..=255 repeated, so the payload is deliberately not
/// valid UTF-8 and `cat -o -` must preserve it byte for byte.
fn binary_body() -> Vec<u8> {
    (0..BIN_LEN).map(|i| (i % 256) as u8).collect()
}

fn path_arg(p: &Path) -> &str {
    p.to_str().expect("temp paths are valid UTF-8")
}

fn write_source_tree(root: &Path) {
    let bin = binary_body();
    let files: [(&str, &[u8]); 6] = [
        ("hello.txt", HELLO_BODY),
        ("empty.txt", EMPTY_BODY),
        (UNICODE_PATH, UNICODE_BODY.as_bytes()),
        (CAFE_PATH, CAFE_BODY),
        (NESTED_A_PATH, NESTED_A_BODY),
        (BIN_PATH, bin.as_slice()),
    ];
    for (rel, data) in files {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create source parent");
        }
        fs::write(&path, data).expect("write source file");
    }
    fs::create_dir_all(root.join("empty-dir")).expect("create empty-dir");
}

// --- CLI plumbing -----------------------------------------------------------

fn describe(out: &Output) -> String {
    format!(
        "exit={:?}\n--- stdout ---\n{}\n--- stderr ---\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// Run the CLI with captured raw stdout/stderr. `cwd` is set for commands that
/// rely on the default output landing (so the test never writes into the
/// workspace), and stdin is always null here.
fn run_raw(args: &[&str], cwd: Option<&Path>) -> Output {
    let mut cmd = cli(args);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.stdin(Stdio::null());
    cmd.output().expect("spawn tuckvyn CLI")
}

fn assert_success(out: &Output, ctx: &str) {
    assert_eq!(
        out.status.code(),
        Some(0),
        "[{ctx}] expected exit 0:\n{}",
        describe(out)
    );
}

/// Product errors: exit code 1, `error [E_*]:` on stderr, nothing on stdout.
fn assert_cli_error(out: &Output, code: &str, ctx: &str) {
    assert_eq!(
        out.status.code(),
        Some(1),
        "[{ctx}] expected exit 1 with error [{code}]:\n{}",
        describe(out)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(&format!("error [{code}]:")),
        "[{ctx}] stderr does not carry error [{code}]:\n{}",
        describe(out)
    );
    assert!(
        out.stdout.is_empty(),
        "[{ctx}] a failing command must not write to stdout:\n{}",
        describe(out)
    );
}

fn json_of(out: &Output, ctx: &str) -> serde_json::Value {
    let text = std::str::from_utf8(&out.stdout)
        .unwrap_or_else(|e| panic!("[{ctx}] stdout is not UTF-8 ({e}):\n{}", describe(out)));
    serde_json::from_str(text.trim())
        .unwrap_or_else(|e| panic!("[{ctx}] stdout is not JSON ({e}):\n{}", describe(out)))
}

fn ok_json(out: &Output, ctx: &str) -> serde_json::Value {
    assert_success(out, ctx);
    json_of(out, ctx)
}

fn assert_no_secret_raw(out: &Output, secret: &str, ctx: &str) {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !stdout.contains(secret),
        "[{ctx}] the password leaked to stdout:\n{}",
        describe(out)
    );
    assert!(
        !stderr.contains(secret),
        "[{ctx}] the password leaked to stderr:\n{}",
        describe(out)
    );
}

/// The CLI binary must be runnable and report the codec mode this test binary
/// was compiled for; otherwise the dual-variant run would silently mix variants.
fn cli_ready(area: &str) -> bool {
    let out = run_raw(&["version", "--json"], None);
    if out.status.code() != Some(0) {
        skip(
            area,
            &format!(
                "tuckvyn CLI not runnable from TUCKVYN_CLI_BIN: {}",
                describe(&out)
            ),
        );
        return false;
    }
    let value = json_of(&out, &format!("{area}/version"));
    assert_eq!(
        value["mode"].as_str(),
        Some(expected_cli_mode()),
        "[{area}] CLI mode {} does not match the codec variant this test binary was built for ({}) - set TUCKVYN_CLI_BIN to the binary built for the same variant:\n{}",
        value["mode"],
        expected_cli_mode(),
        describe(&out)
    );
    true
}

/// Create an archive with the product CLI itself from the fixture source tree.
fn create_via_cli(src: &Path, archive: &Path, format_name: &str, sources: &[&str], ctx: &str) {
    let _ = create_with_args(src, archive, format_name, sources, &[], ctx);
}

/// Like [`create_via_cli`], with extra `create` arguments (for example
/// `--password`). Creation output is checked and the password, when used, must
/// never appear in it.
fn create_with_args(
    src: &Path,
    archive: &Path,
    format_name: &str,
    sources: &[&str],
    extra: &[&str],
    ctx: &str,
) -> Output {
    let source_paths: Vec<PathBuf> = sources.iter().map(|name| src.join(name)).collect();
    let mut args: Vec<String> = vec![
        "create".into(),
        "--format".into(),
        format_name.into(),
        "-o".into(),
        path_arg(archive).into(),
    ];
    for source in &source_paths {
        args.push(path_arg(source).into());
    }
    args.push("--json".into());
    for arg in extra {
        args.push((*arg).into());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = run_raw(&refs, None);
    assert_success(&out, &format!("{ctx}/create"));
    assert!(
        archive.is_file(),
        "[{ctx}/create] archive was not produced at {archive:?}:\n{}",
        describe(&out)
    );
    out
}

fn browse(archive: &Path, extra: &[&str]) -> Output {
    let mut args: Vec<&str> = vec!["browse", path_arg(archive)];
    args.extend_from_slice(extra);
    run_raw(&args, None)
}

// --- listing assertions -----------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Expect {
    path: &'static str,
    is_dir: bool,
    /// Exact `size` for files; directories report 0 or null depending on format.
    size: Option<usize>,
}

const fn dir(path: &'static str) -> Expect {
    Expect {
        path,
        is_dir: true,
        size: None,
    }
}

fn file(path: &'static str, body: &[u8]) -> Expect {
    Expect {
        path,
        is_dir: false,
        size: Some(body.len()),
    }
}

fn root_expected() -> Vec<Expect> {
    vec![
        dir("empty-dir"),
        dir("nested"),
        dir("unicode"),
        file("empty.txt", EMPTY_BODY),
        file("hello.txt", HELLO_BODY),
    ]
}

fn nested_expected() -> Vec<Expect> {
    vec![dir("nested/sub"), file(NESTED_A_PATH, NESTED_A_BODY)]
}

fn unicode_expected() -> Vec<Expect> {
    vec![
        file(CAFE_PATH, CAFE_BODY),
        file(UNICODE_PATH, UNICODE_BODY.as_bytes()),
    ]
}

/// Assert the JSON listing contract for an unencrypted archive: exact entry
/// order (directories before files, lowercase-name ascending), exactly the six
/// contract keys per entry, and the echoed `path` spelling.
fn assert_listing(
    value: &serde_json::Value,
    archive: &Path,
    format_name: &str,
    path_echo: &str,
    expected: &[Expect],
    ctx: &str,
) {
    assert_eq!(
        value["format"].as_str(),
        Some(format_name),
        "[{ctx}] wrong format field: {value}"
    );
    assert_eq!(
        value["path"].as_str(),
        Some(path_echo),
        "[{ctx}] wrong path field: {value}"
    );
    assert_eq!(
        value["archive"].as_str(),
        Some(path_arg(archive)),
        "[{ctx}] wrong archive field: {value}"
    );
    let entries = value["entries"]
        .as_array()
        .unwrap_or_else(|| panic!("[{ctx}] entries array is missing: {value}"));
    let got: Vec<(String, bool)> = entries
        .iter()
        .map(|e| {
            (
                e["path"].as_str().expect("entry.path").to_string(),
                e["is_dir"].as_bool().expect("entry.is_dir"),
            )
        })
        .collect();
    let want: Vec<(String, bool)> = expected
        .iter()
        .map(|e| (e.path.to_string(), e.is_dir))
        .collect();
    assert_eq!(got, want, "[{ctx}] entry list/order mismatch: {value}");
    for (entry, exp) in entries.iter().zip(expected) {
        let mut keys: Vec<&str> = entry
            .as_object()
            .unwrap_or_else(|| panic!("[{ctx}] entry is not an object: {entry}"))
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "encrypted",
                "is_dir",
                "modified",
                "packed_size",
                "path",
                "size"
            ],
            "[{ctx}] entry keys changed for {entry}"
        );
        assert_eq!(
            entry["is_dir"].as_bool(),
            Some(exp.is_dir),
            "[{ctx}] is_dir mismatch for {entry}"
        );
        assert_eq!(
            entry["encrypted"].as_bool(),
            Some(false),
            "[{ctx}] unencrypted archive reports an encrypted entry: {entry}"
        );
        if let Some(size) = exp.size {
            assert_eq!(
                entry["size"].as_u64(),
                Some(size as u64),
                "[{ctx}] size mismatch for {entry}"
            );
        } else {
            assert!(
                entry["size"].is_u64() || entry["size"].is_null(),
                "[{ctx}] directory size must be an integer or null: {entry}"
            );
        }
        assert!(
            entry["packed_size"].is_u64() || entry["packed_size"].is_null(),
            "[{ctx}] packed_size must be an integer or null: {entry}"
        );
        assert!(
            entry["modified"].is_i64() || entry["modified"].is_null(),
            "[{ctx}] modified must be an integer or null: {entry}"
        );
    }
}

/// Assert the plain-text table: fixed header, one row per entry in the same
/// order as JSON, six tab-separated columns, `no` in ENCRYPTED.
fn assert_text_listing(out: &Output, expected: &[Expect], ctx: &str) {
    assert_success(out, ctx);
    let stdout = std::str::from_utf8(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "[{ctx}] text listing is not UTF-8 ({e}):\n{}",
            describe(out)
        )
    });
    let mut lines = stdout.lines();
    assert_eq!(
        lines.next(),
        Some("TYPE\tSIZE\tPACKED\tMODIFIED\tENCRYPTED\tNAME"),
        "[{ctx}] header mismatch:\n{stdout}"
    );
    let rows: Vec<&str> = lines.collect();
    assert_eq!(
        rows.len(),
        expected.len(),
        "[{ctx}] row count mismatch:\n{stdout}"
    );
    for (row, exp) in rows.iter().zip(expected) {
        let cols: Vec<&str> = row.split('\t').collect();
        assert_eq!(cols.len(), 6, "[{ctx}] row is not six columns: {row:?}");
        assert_eq!(
            cols[0],
            if exp.is_dir { "dir" } else { "file" },
            "[{ctx}] TYPE column mismatch: {row:?}"
        );
        assert_eq!(
            cols[4], "no",
            "[{ctx}] unencrypted archive reports encrypted in text mode: {row:?}"
        );
        assert_eq!(
            cols[5], exp.path,
            "[{ctx}] NAME column/order mismatch: {row:?}"
        );
        if let Some(size) = exp.size {
            assert_eq!(
                cols[1],
                size.to_string(),
                "[{ctx}] SIZE column mismatch: {row:?}"
            );
        }
    }
}

// --- browse -----------------------------------------------------------------

#[test]
fn browse_lists_archives_like_folders_in_json_and_text() {
    let area = "browse";
    if !cli_ready(area) {
        return;
    }
    let svc = service();
    let td = tempfile::tempdir().expect("tempdir");
    let src = td.path().join("src");
    write_source_tree(&src);

    for (fmt_name, fmt) in FORMATS {
        let ctx = format!("{area}/{fmt_name}");
        if caps_or_skip(&format!("{area}/{fmt_name}"), &svc, fmt, true).is_none() {
            continue;
        }
        let archive = td.path().join(format!("bundle.{fmt_name}"));
        create_via_cli(&src, &archive, fmt_name, &SOURCE_NAMES, &ctx);

        // Root via default path: JSON.
        let out = browse(&archive, &["--json"]);
        let value = ok_json(&out, &format!("{ctx}/root-json"));
        assert_listing(
            &value,
            &archive,
            fmt_name,
            "/",
            &root_expected(),
            &format!("{ctx}/root-json"),
        );

        // Root via default path: plain text.
        let out = browse(&archive, &[]);
        assert_text_listing(&out, &root_expected(), &format!("{ctx}/root-text"));

        // Nested directory: JSON and text use full archive-relative paths.
        let out = browse(&archive, &["--path", "nested", "--json"]);
        let value = ok_json(&out, &format!("{ctx}/nested-json"));
        assert_listing(
            &value,
            &archive,
            fmt_name,
            "nested",
            &nested_expected(),
            &format!("{ctx}/nested-json"),
        );
        let out = browse(&archive, &["--path", "nested"]);
        assert_text_listing(&out, &nested_expected(), &format!("{ctx}/nested-text"));

        // Unicode directory: both `unicode` and `/unicode/` select the same
        // listing, and the echoed `path` is the request spelling.
        for spelling in ["unicode", "/unicode/"] {
            let out = browse(&archive, &["--path", spelling, "--json"]);
            let value = ok_json(&out, &format!("{ctx}/unicode-json"));
            assert_listing(
                &value,
                &archive,
                fmt_name,
                spelling,
                &unicode_expected(),
                &format!("{ctx}/unicode-json {spelling}"),
            );
        }
        let out = browse(&archive, &["--path", "unicode"]);
        assert_text_listing(&out, &unicode_expected(), &format!("{ctx}/unicode-text"));

        // Empty directory: valid, header-only text table, empty JSON array.
        let out = browse(&archive, &["--path", "empty-dir", "--json"]);
        let value = ok_json(&out, &format!("{ctx}/empty-json"));
        assert_listing(
            &value,
            &archive,
            fmt_name,
            "empty-dir",
            &[],
            &format!("{ctx}/empty-json"),
        );
        let out = browse(&archive, &["--path", "empty-dir"]);
        assert_text_listing(&out, &[], &format!("{ctx}/empty-text"));

        // Parent segments in the browse request clamp at the archive root and
        // never address anything outside the archive.
        let out = browse(&archive, &["--path", "../..", "--json"]);
        let value = ok_json(&out, &format!("{ctx}/parent-clamp"));
        assert_listing(
            &value,
            &archive,
            fmt_name,
            "../..",
            &root_expected(),
            &format!("{ctx}/parent-clamp"),
        );

        // Unknown directory and a file used as a directory are explicit E_IO.
        let out = browse(&archive, &["--path", "no-such-dir", "--json"]);
        assert_cli_error(&out, "E_IO", &format!("{ctx}/unknown-dir"));
        let out = browse(&archive, &["--path", "hello.txt", "--json"]);
        assert_cli_error(&out, "E_IO", &format!("{ctx}/file-as-dir"));
    }
}

// --- cat --------------------------------------------------------------------

#[test]
fn cat_writes_files_and_stdout_with_limit_overwrite_and_stable_errors() {
    let area = "cat";
    if !cli_ready(area) {
        return;
    }
    let svc = service();
    let td = tempfile::tempdir().expect("tempdir");
    let src = td.path().join("src");
    write_source_tree(&src);

    for (fmt_name, fmt) in FORMATS {
        let ctx = format!("{area}/{fmt_name}");
        if caps_or_skip(&format!("{area}/{fmt_name}"), &svc, fmt, true).is_none() {
            continue;
        }
        let archive = td.path().join(format!("bundle.{fmt_name}"));
        create_via_cli(&src, &archive, fmt_name, &SOURCE_NAMES, &ctx);
        let work = td.path().join(format!("work-{fmt_name}"));
        fs::create_dir_all(&work).expect("create work dir");

        // Explicit -o: parent directories are created and the bytes match.
        let explicit = work.join("explicit").join("deep").join("hello.out");
        let out = run_raw(
            &[
                "cat",
                path_arg(&archive),
                "hello.txt",
                "-o",
                path_arg(&explicit),
            ],
            None,
        );
        assert_success(&out, &format!("{ctx}/explicit"));
        assert_eq!(
            fs::read(&explicit).expect("read explicit output"),
            HELLO_BODY,
            "[{ctx}] explicit -o content mismatch"
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.contains(&format!(
                "wrote {} bytes to {} (entry hello.txt)",
                HELLO_BODY.len(),
                path_arg(&explicit)
            )),
            "[{ctx}] unexpected success message: {stdout:?}"
        );
        assert!(
            out.stderr.is_empty(),
            "[{ctx}] explicit -o wrote to stderr:\n{}",
            describe(&out)
        );

        // Default landing: the entry basename lands in the working directory,
        // not the archive-relative subpath.
        let cwd = work.join("cwd-default");
        fs::create_dir_all(&cwd).expect("create cwd");
        let out = run_raw(&["cat", path_arg(&archive), UNICODE_PATH], Some(&cwd));
        assert_success(&out, &format!("{ctx}/default"));
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.contains(&format!(
                "wrote {} bytes to 说明.txt (entry unicode/说明.txt)",
                UNICODE_BODY.len()
            )),
            "[{ctx}] unexpected default-landing message: {stdout:?}"
        );
        assert_eq!(
            collect_all_paths(&cwd),
            vec!["说明.txt".to_string()],
            "[{ctx}] default landing wrote unexpected paths in cwd"
        );
        assert_eq!(
            fs::read(cwd.join("说明.txt")).expect("read default output"),
            UNICODE_BODY.as_bytes(),
            "[{ctx}] default landing content mismatch"
        );

        // Default landing respects the overwrite policy too.
        let out = run_raw(&["cat", path_arg(&archive), UNICODE_PATH], Some(&cwd));
        assert_cli_error(&out, "E_CONFLICT", &format!("{ctx}/default-conflict"));
        assert_eq!(
            fs::read(cwd.join("说明.txt")).expect("read default output"),
            UNICODE_BODY.as_bytes(),
            "[{ctx}] E_CONFLICT must not touch the existing file"
        );

        // `-o -`: exact raw bytes, including a payload that is not valid UTF-8.
        let out = run_raw(&["cat", path_arg(&archive), BIN_PATH, "-o", "-"], None);
        assert_success(&out, &format!("{ctx}/stdout-binary"));
        assert_eq!(
            out.stdout,
            binary_body(),
            "[{ctx}] stdout '-' did not preserve the binary entry byte for byte"
        );
        assert!(
            out.stderr.is_empty(),
            "[{ctx}] stdout '-' wrote to stderr:\n{}",
            describe(&out)
        );
        let out = run_raw(&["cat", path_arg(&archive), UNICODE_PATH, "-o", "-"], None);
        assert_success(&out, &format!("{ctx}/stdout-unicode"));
        assert_eq!(
            out.stdout,
            UNICODE_BODY.as_bytes(),
            "[{ctx}] stdout '-' content mismatch for unicode entry"
        );

        // --limit below the entry size is E_LIMIT_EXCEEDED: no file, no stdout.
        let limited = work.join("limited.out");
        let too_small = (HELLO_BODY.len() - 1).to_string();
        let out = run_raw(
            &[
                "cat",
                path_arg(&archive),
                "hello.txt",
                "-o",
                path_arg(&limited),
                "--limit",
                &too_small,
            ],
            None,
        );
        assert_cli_error(&out, "E_LIMIT_EXCEEDED", &format!("{ctx}/limit-file"));
        assert!(
            !limited.exists(),
            "[{ctx}] --limit overflow still created the output file"
        );
        let out = run_raw(
            &[
                "cat",
                path_arg(&archive),
                "hello.txt",
                "-o",
                "-",
                "--limit",
                &too_small,
            ],
            None,
        );
        assert_cli_error(&out, "E_LIMIT_EXCEEDED", &format!("{ctx}/limit-stdout"));

        // --limit equal to the entry size is the exact boundary and must work.
        let exact = work.join("exact.out");
        let fits = HELLO_BODY.len().to_string();
        let out = run_raw(
            &[
                "cat",
                path_arg(&archive),
                "hello.txt",
                "-o",
                path_arg(&exact),
                "--limit",
                &fits,
            ],
            None,
        );
        assert_success(&out, &format!("{ctx}/limit-exact"));
        assert_eq!(
            fs::read(&exact).expect("read exact-limit output"),
            HELLO_BODY,
            "[{ctx}] --limit equal to size changed the content"
        );

        // Existing explicit output: E_CONFLICT without --overwrite (file kept),
        // replaced with --overwrite.
        let out = run_raw(
            &[
                "cat",
                path_arg(&archive),
                NESTED_A_PATH,
                "-o",
                path_arg(&explicit),
            ],
            None,
        );
        assert_cli_error(&out, "E_CONFLICT", &format!("{ctx}/conflict"));
        assert_eq!(
            fs::read(&explicit).expect("read explicit output"),
            HELLO_BODY,
            "[{ctx}] E_CONFLICT modified the existing output file"
        );
        let out = run_raw(
            &[
                "cat",
                path_arg(&archive),
                NESTED_A_PATH,
                "-o",
                path_arg(&explicit),
                "--overwrite",
            ],
            None,
        );
        assert_success(&out, &format!("{ctx}/overwrite"));
        assert_eq!(
            fs::read(&explicit).expect("read overwritten output"),
            NESTED_A_BODY,
            "[{ctx}] --overwrite did not replace the target"
        );

        // Missing entry and directory entry: explicit E_IO, no output file.
        let missing = work.join("missing.out");
        let out = run_raw(
            &[
                "cat",
                path_arg(&archive),
                "no/such-entry.txt",
                "-o",
                path_arg(&missing),
            ],
            None,
        );
        assert_cli_error(&out, "E_IO", &format!("{ctx}/missing-entry"));
        assert!(
            !missing.exists(),
            "[{ctx}] failed cat of a missing entry created the output file"
        );
        let dir_target = work.join("dir.out");
        let out = run_raw(
            &[
                "cat",
                path_arg(&archive),
                "nested",
                "-o",
                path_arg(&dir_target),
            ],
            None,
        );
        assert_cli_error(&out, "E_IO", &format!("{ctx}/dir-entry"));
        assert!(
            !dir_target.exists(),
            "[{ctx}] failed cat of a directory entry created the output file"
        );

        // No staging/temp artefacts left anywhere we wrote.
        assert_no_temp_leftovers(&work, &ctx);
    }
}

// --- encrypted archives -----------------------------------------------------

fn assert_no_secret_cli(out: &CliOutput, secret: &str, ctx: &str) {
    assert!(
        !out.stdout.contains(secret),
        "[{ctx}] the password leaked to stdout: {}",
        out.stdout
    );
    assert!(
        !out.stderr.contains(secret),
        "[{ctx}] the password leaked to stderr: {}",
        out.stderr
    );
}

fn assert_cli_text_success(out: &CliOutput, ctx: &str) {
    assert_eq!(
        out.status,
        Some(0),
        "[{ctx}] expected exit 0:\nstdout: {}\nstderr: {}",
        out.stdout,
        out.stderr
    );
}

/// Root listing of the encrypted fixture (`unicode/`, `empty.txt`, `hello.txt`):
/// directories first, then files; files are marked encrypted, the directory is
/// not; sizes still come from the unencrypted metadata.
fn assert_encrypted_root(value: &serde_json::Value, archive: &Path, format_name: &str, ctx: &str) {
    assert_eq!(
        value["format"].as_str(),
        Some(format_name),
        "[{ctx}] format: {value}"
    );
    assert_eq!(
        value["archive"].as_str(),
        Some(path_arg(archive)),
        "[{ctx}] archive: {value}"
    );
    assert_eq!(value["path"].as_str(), Some("/"), "[{ctx}] path: {value}");
    let entries = value["entries"]
        .as_array()
        .unwrap_or_else(|| panic!("[{ctx}] entries missing: {value}"));
    let got: Vec<(&str, bool, bool)> = entries
        .iter()
        .map(|e| {
            (
                e["path"].as_str().expect("entry.path"),
                e["is_dir"].as_bool().expect("entry.is_dir"),
                e["encrypted"].as_bool().expect("entry.encrypted"),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            ("unicode", true, false),
            ("empty.txt", false, true),
            ("hello.txt", false, true)
        ],
        "[{ctx}] encrypted root listing/order mismatch: {value}"
    );
    assert_eq!(
        entries[1]["size"].as_u64(),
        Some(0),
        "[{ctx}] encrypted empty.txt size metadata: {value}"
    );
    assert_eq!(
        entries[2]["size"].as_u64(),
        Some(HELLO_BODY.len() as u64),
        "[{ctx}] encrypted hello.txt size metadata: {value}"
    );
}

#[test]
fn encrypted_archives_require_the_right_password_for_browse_and_cat() {
    let area = "browse/encrypted";
    if !cli_ready(area) {
        return;
    }
    let svc = service();
    let td = tempfile::tempdir().expect("tempdir");
    let src = td.path().join("src");
    write_source_tree(&src);
    let enc_sources: [&str; 3] = ["hello.txt", "empty.txt", "unicode"];

    for (fmt_name, fmt) in [("zip", FormatId::Zip), ("7z", FormatId::SevenZ)] {
        let ctx = format!("{area}/{fmt_name}");
        if caps_or_skip(&format!("{area}/{fmt_name}"), &svc, fmt, true).is_none() {
            continue;
        }
        let archive = td.path().join(format!("secret.{fmt_name}"));
        let out = create_with_args(
            &src,
            &archive,
            fmt_name,
            &enc_sources,
            &["--password", PASSWORD],
            &ctx,
        );
        assert_no_secret_raw(&out, PASSWORD, &format!("{ctx}/create"));

        // browse --password: metadata plus names, files flagged encrypted.
        let out = browse(&archive, &["--json", "--password", PASSWORD]);
        assert_no_secret_raw(&out, PASSWORD, &format!("{ctx}/browse-flag"));
        let value = ok_json(&out, &format!("{ctx}/browse-flag"));
        assert_encrypted_root(&value, &archive, fmt_name, &format!("{ctx}/browse-flag"));

        // browse --path unicode --password: entries inside a directory are flagged too.
        let out = browse(
            &archive,
            &["--path", "unicode", "--json", "--password", PASSWORD],
        );
        assert_no_secret_raw(&out, PASSWORD, &format!("{ctx}/browse-flag-unicode"));
        let value = ok_json(&out, &format!("{ctx}/browse-flag-unicode"));
        assert_eq!(
            value["path"].as_str(),
            Some("unicode"),
            "[{ctx}] subdir path echo: {value}"
        );
        let entries = value["entries"].as_array().expect("entries");
        let got: Vec<(&str, bool, bool)> = entries
            .iter()
            .map(|e| {
                (
                    e["path"].as_str().expect("entry.path"),
                    e["is_dir"].as_bool().expect("entry.is_dir"),
                    e["encrypted"].as_bool().expect("entry.encrypted"),
                )
            })
            .collect();
        assert_eq!(
            got,
            vec![(CAFE_PATH, false, true), (UNICODE_PATH, false, true)],
            "[{ctx}] encrypted subdir listing mismatch: {value}"
        );
        assert_eq!(
            entries[0]["size"].as_u64(),
            Some(CAFE_BODY.len() as u64),
            "[{ctx}] café-über.txt size metadata: {value}"
        );
        assert_eq!(
            entries[1]["size"].as_u64(),
            Some(UNICODE_BODY.len() as u64),
            "[{ctx}] unicode size metadata: {value}"
        );

        // browse text --password: ENCRYPTED column says yes for files, no for the directory.
        let out = browse(&archive, &["--password", PASSWORD]);
        assert_success(&out, &format!("{ctx}/browse-text"));
        assert_no_secret_raw(&out, PASSWORD, &format!("{ctx}/browse-text"));
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let rows: Vec<&str> = text.lines().skip(1).collect();
        assert_eq!(rows.len(), 3, "[{ctx}] text rows:\n{text}");
        assert!(
            rows[0].starts_with("dir\t") && rows[0].ends_with("\tno\tunicode"),
            "[{ctx}] directory row must not be marked encrypted: {:?}",
            rows[0]
        );
        assert!(
            rows[1].starts_with("file\t0\t") && rows[1].ends_with("\tyes\tempty.txt"),
            "[{ctx}] empty.txt row mismatch: {:?}",
            rows[1]
        );
        assert!(
            rows[2].starts_with(&format!("file\t{}\t", HELLO_BODY.len()))
                && rows[2].ends_with("\tyes\thello.txt"),
            "[{ctx}] hello.txt row mismatch: {:?}",
            rows[2]
        );

        // browse --password-stdin
        let out = run_cli(
            &["browse", path_arg(&archive), "--json", "--password-stdin"],
            Some(&format!("{PASSWORD}\n")),
        );
        assert_no_secret_cli(&out, PASSWORD, &format!("{ctx}/browse-stdin"));
        assert_cli_text_success(&out, &format!("{ctx}/browse-stdin"));
        let value: serde_json::Value =
            serde_json::from_str(out.stdout.trim()).expect("browse --password-stdin JSON");
        assert_encrypted_root(&value, &archive, fmt_name, &format!("{ctx}/browse-stdin"));

        // browse with TUCKUYN_PASSWORD
        let out = run_cli_env(
            &["browse", path_arg(&archive), "--json"],
            None,
            &[("TUCKUYN_PASSWORD", PASSWORD)],
        );
        assert_no_secret_cli(&out, PASSWORD, &format!("{ctx}/browse-env"));
        assert_cli_text_success(&out, &format!("{ctx}/browse-env"));
        let value: serde_json::Value =
            serde_json::from_str(out.stdout.trim()).expect("browse TUCKUYN_PASSWORD JSON");
        assert_encrypted_root(&value, &archive, fmt_name, &format!("{ctx}/browse-env"));

        // browse without any password still opens the container and lists only
        // metadata (names + encrypted flags); plaintext is never returned.
        let out = browse(&archive, &["--json"]);
        let value = ok_json(&out, &format!("{ctx}/browse-no-password"));
        assert_encrypted_root(
            &value,
            &archive,
            fmt_name,
            &format!("{ctx}/browse-no-password"),
        );

        // browse with the wrong password is an explicit E_WRONG_PASSWORD.
        let out = browse(&archive, &["--json", "--password", WRONG_PASSWORD]);
        assert_cli_error(
            &out,
            "E_WRONG_PASSWORD",
            &format!("{ctx}/browse-wrong-password"),
        );
        assert_no_secret_raw(
            &out,
            WRONG_PASSWORD,
            &format!("{ctx}/browse-wrong-password"),
        );
        assert_no_secret_raw(&out, PASSWORD, &format!("{ctx}/browse-wrong-password"));
        let out = browse(&archive, &["--password", WRONG_PASSWORD]);
        assert_cli_error(
            &out,
            "E_WRONG_PASSWORD",
            &format!("{ctx}/browse-text-wrong-password"),
        );

        let work = td.path().join(format!("work-{fmt_name}"));
        fs::create_dir_all(&work).expect("create work dir");

        // cat without a password: E_PASSWORD_REQUIRED, no file, nothing on stdout.
        let nopw = work.join("no-password.out");
        let out = run_raw(
            &[
                "cat",
                path_arg(&archive),
                "hello.txt",
                "-o",
                path_arg(&nopw),
            ],
            None,
        );
        assert_cli_error(
            &out,
            "E_PASSWORD_REQUIRED",
            &format!("{ctx}/cat-no-password"),
        );
        assert!(
            !nopw.exists(),
            "[{ctx}] encrypted cat without a password created the output file"
        );
        let out = run_raw(&["cat", path_arg(&archive), "hello.txt", "-o", "-"], None);
        assert_cli_error(
            &out,
            "E_PASSWORD_REQUIRED",
            &format!("{ctx}/cat-no-password-stdout"),
        );

        // cat with the wrong password: E_WRONG_PASSWORD, no file, no stdout plaintext.
        let wrong = work.join("wrong-password.out");
        let out = run_raw(
            &[
                "cat",
                path_arg(&archive),
                "hello.txt",
                "-o",
                path_arg(&wrong),
                "--password",
                WRONG_PASSWORD,
            ],
            None,
        );
        assert_cli_error(
            &out,
            "E_WRONG_PASSWORD",
            &format!("{ctx}/cat-wrong-password"),
        );
        assert!(
            !wrong.exists(),
            "[{ctx}] encrypted cat with a wrong password created the output file"
        );
        assert_no_secret_raw(&out, WRONG_PASSWORD, &format!("{ctx}/cat-wrong-password"));
        let out = run_raw(
            &[
                "cat",
                path_arg(&archive),
                "hello.txt",
                "-o",
                "-",
                "--password",
                WRONG_PASSWORD,
            ],
            None,
        );
        assert_cli_error(
            &out,
            "E_WRONG_PASSWORD",
            &format!("{ctx}/cat-wrong-password-stdout"),
        );

        // cat with the right password via --password.
        let good_flag = work.join("good-flag.out");
        let out = run_raw(
            &[
                "cat",
                path_arg(&archive),
                "hello.txt",
                "-o",
                path_arg(&good_flag),
                "--password",
                PASSWORD,
            ],
            None,
        );
        assert_success(&out, &format!("{ctx}/cat-password-flag"));
        assert_no_secret_raw(&out, PASSWORD, &format!("{ctx}/cat-password-flag"));
        assert_eq!(
            fs::read(&good_flag).expect("read decrypted output"),
            HELLO_BODY,
            "[{ctx}] cat --password content mismatch"
        );

        // cat with the right password via --password-stdin.
        let good_stdin = work.join("good-stdin.out");
        let out = run_cli(
            &[
                "cat",
                path_arg(&archive),
                "hello.txt",
                "-o",
                path_arg(&good_stdin),
                "--password-stdin",
            ],
            Some(&format!("{PASSWORD}\n")),
        );
        assert_no_secret_cli(&out, PASSWORD, &format!("{ctx}/cat-password-stdin"));
        assert_cli_text_success(&out, &format!("{ctx}/cat-password-stdin"));
        assert_eq!(
            fs::read(&good_stdin).expect("read decrypted stdin output"),
            HELLO_BODY,
            "[{ctx}] cat --password-stdin content mismatch"
        );

        // cat with the right password via TUCKUYN_PASSWORD.
        let good_env = work.join("good-env.out");
        let out = run_cli_env(
            &[
                "cat",
                path_arg(&archive),
                "hello.txt",
                "-o",
                path_arg(&good_env),
            ],
            None,
            &[("TUCKUYN_PASSWORD", PASSWORD)],
        );
        assert_no_secret_cli(&out, PASSWORD, &format!("{ctx}/cat-password-env"));
        assert_cli_text_success(&out, &format!("{ctx}/cat-password-env"));
        assert_eq!(
            fs::read(&good_env).expect("read decrypted env output"),
            HELLO_BODY,
            "[{ctx}] cat TUCKUYN_PASSWORD content mismatch"
        );

        // cat --password ... -o -: raw plaintext bytes, password never echoed.
        let out = run_raw(
            &[
                "cat",
                path_arg(&archive),
                "hello.txt",
                "-o",
                "-",
                "--password",
                PASSWORD,
            ],
            None,
        );
        assert_success(&out, &format!("{ctx}/cat-password-stdout"));
        assert_eq!(
            out.stdout, HELLO_BODY,
            "[{ctx}] cat --password -o - content mismatch"
        );
        assert_no_secret_raw(&out, PASSWORD, &format!("{ctx}/cat-password-stdout"));

        // Failed encrypted cat calls left no files behind; only the three good outputs exist.
        let written = collect_all_paths(&work);
        assert_eq!(
            written,
            vec![
                "good-env.out".to_string(),
                "good-flag.out".to_string(),
                "good-stdin.out".to_string()
            ],
            "[{ctx}] encrypted cat produced unexpected files"
        );
    }

    skip(
        "browse/encryption/tar.gz",
        "capability: TAR.GZ has no encryption support; encrypted browse/cat paths are covered by ZIP and 7z",
    );
}

// --- missing / corrupt archives ---------------------------------------------

#[test]
fn missing_and_corrupt_archives_fail_with_stable_codes() {
    let area = "browse/corrupt";
    if !cli_ready(area) {
        return;
    }
    let svc = service();
    let td = tempfile::tempdir().expect("tempdir");
    let src = td.path().join("src");
    write_source_tree(&src);
    let work = td.path().join("work");
    fs::create_dir_all(&work).expect("create work dir");

    // Missing archive path: E_IO for both browse and cat, no output file.
    let missing = td.path().join("does-not-exist.zip");
    let out = browse(&missing, &["--json"]);
    assert_cli_error(&out, "E_IO", &format!("{area}/missing-browse"));
    let out = browse(&missing, &[]);
    assert_cli_error(&out, "E_IO", &format!("{area}/missing-browse-text"));
    let missing_out = work.join("missing.out");
    let out = run_raw(
        &[
            "cat",
            path_arg(&missing),
            "hello.txt",
            "-o",
            path_arg(&missing_out),
        ],
        None,
    );
    assert_cli_error(&out, "E_IO", &format!("{area}/missing-cat"));
    assert!(
        !missing_out.exists(),
        "[{area}] cat of a missing archive created the output file"
    );

    // Plain garbage with a .zip name: E_CORRUPT_ARCHIVE, never a panic or E_IO.
    let garbage = td.path().join("garbage.zip");
    fs::write(
        &garbage,
        b"this is not an archive at all, just some plain text bytes that are long enough to miss the header checks",
    )
    .expect("write garbage");
    let out = browse(&garbage, &["--json"]);
    assert_cli_error(&out, "E_CORRUPT_ARCHIVE", &format!("{area}/garbage-browse"));
    let out = browse(&garbage, &[]);
    assert_cli_error(
        &out,
        "E_CORRUPT_ARCHIVE",
        &format!("{area}/garbage-browse-text"),
    );
    let garbage_out = work.join("garbage.out");
    let out = run_raw(
        &[
            "cat",
            path_arg(&garbage),
            "hello.txt",
            "-o",
            path_arg(&garbage_out),
        ],
        None,
    );
    assert_cli_error(&out, "E_CORRUPT_ARCHIVE", &format!("{area}/garbage-cat"));
    assert!(
        !garbage_out.exists(),
        "[{area}] cat of a corrupt archive created the output file"
    );
    let out = run_raw(&["cat", path_arg(&garbage), "hello.txt", "-o", "-"], None);
    assert_cli_error(
        &out,
        "E_CORRUPT_ARCHIVE",
        &format!("{area}/garbage-cat-stdout"),
    );

    // Truncated real archives of every format: browse (json + text) and cat all
    // report E_CORRUPT_ARCHIVE and write nothing.
    for (fmt_name, fmt) in FORMATS {
        let ctx = format!("{area}/{fmt_name}");
        if caps_or_skip(&format!("{area}/{fmt_name}"), &svc, fmt, true).is_none() {
            continue;
        }
        let full = td.path().join(format!("full.{fmt_name}"));
        create_via_cli(&src, &full, fmt_name, &SOURCE_NAMES, &ctx);
        let bytes = fs::read(&full).expect("read full archive");
        assert!(
            bytes.len() > 16,
            "[{ctx}] test archive unexpectedly tiny ({} bytes)",
            bytes.len()
        );
        let cut = td.path().join(format!("truncated.{fmt_name}"));
        fs::write(&cut, &bytes[..bytes.len() / 2]).expect("write truncated archive");

        let out = browse(&cut, &["--json"]);
        assert_cli_error(
            &out,
            "E_CORRUPT_ARCHIVE",
            &format!("{ctx}/truncated-browse"),
        );
        let out = browse(&cut, &[]);
        assert_cli_error(
            &out,
            "E_CORRUPT_ARCHIVE",
            &format!("{ctx}/truncated-browse-text"),
        );
        let cut_out = work.join(format!("truncated-{fmt_name}.out"));
        let out = run_raw(
            &["cat", path_arg(&cut), "hello.txt", "-o", path_arg(&cut_out)],
            None,
        );
        assert_cli_error(&out, "E_CORRUPT_ARCHIVE", &format!("{ctx}/truncated-cat"));
        assert!(
            !cut_out.exists(),
            "[{ctx}] cat of a truncated archive created the output file"
        );
        let out = run_raw(&["cat", path_arg(&cut), "hello.txt", "-o", "-"], None);
        assert_cli_error(
            &out,
            "E_CORRUPT_ARCHIVE",
            &format!("{ctx}/truncated-cat-stdout"),
        );
    }
    // The only files under `work` are none: every failing cat above refused to create output.
    assert!(
        collect_all_paths(&work).is_empty(),
        "[{area}] failing cat calls left files behind: {:?}",
        collect_all_paths(&work)
    );
}

// --- hostile entry names and request spellings ------------------------------

const EVIL_RAW: &str = "../evil.txt";
const ESCAPE_RAW: &str = "sub/../../escape.txt";
const EVIL_BODY: &[u8] = b"EVIL-OUTSIDE-PAYLOAD";
const ESCAPE_BODY: &[u8] = b"ESCAPE-OUTSIDE-PAYLOAD";
const WIN_EVIL_RAW: &str = r"..\evil.txt";
const WIN_EVIL_BODY: &[u8] = b"WIN-EVIL-PAYLOAD";
const ABS_RAW: &str = "/etc/passwd";
const ABS_BODY: &[u8] = b"ARCHIVE-PASSWD-MARKER";
const WIN_DRIVE_REQ: &str = r"C:\Windows\win.ini";

#[test]
fn hostile_entry_names_are_confined_by_browse_cat_and_extract() {
    let area = "browse/hostile";
    if !cli_ready(area) {
        return;
    }
    let svc = service();
    if caps_or_skip(&format!("{area}/zip"), &svc, FormatId::Zip, true).is_none() {
        return;
    }

    // Raw attacker-controlled names, byte for byte, no sanitising in the builder.
    let td = tempfile::tempdir().expect("tempdir");
    let archive = td.path().join("hostile.zip");
    fs::write(
        &archive,
        build_zip(&[
            Entry::stored(EVIL_RAW, EVIL_BODY.to_vec()),
            Entry::stored(ESCAPE_RAW, ESCAPE_BODY.to_vec()),
        ]),
    )
    .expect("write hostile zip");

    // --- browse: no crash, only normalized archive-internal names ----------
    let out = browse(&archive, &["--json"]);
    let value = ok_json(&out, &format!("{area}/browse-json"));
    let entries = value["entries"].as_array().expect("entries");
    let got: Vec<(&str, bool)> = entries
        .iter()
        .map(|e| {
            (
                e["path"].as_str().expect("entry.path"),
                e["is_dir"].as_bool().expect("entry.is_dir"),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![("escape.txt", false), ("evil.txt", false)],
        "[{area}] hostile entry names must be exposed only in normalized form: {value}"
    );
    for entry in entries {
        let path = entry["path"].as_str().expect("path");
        assert!(
            !path.contains("..")
                && !path.starts_with('/')
                && !path.contains('\\')
                && !path.contains(':'),
            "[{area}] browse exposed a non-normalized name: {path:?}"
        );
        let expected_size = if path == "escape.txt" {
            ESCAPE_BODY.len() as u64
        } else {
            EVIL_BODY.len() as u64
        };
        assert_eq!(
            entry["size"].as_u64(),
            Some(expected_size),
            "[{area}] hostile entry size metadata: {entry}"
        );
    }
    let out = browse(&archive, &[]);
    assert_success(&out, &format!("{area}/browse-text"));
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        !text.contains("..") && !text.contains('\\'),
        "[{area}] text listing leaked a traversal spelling:\n{text}"
    );
    assert!(
        text.lines().any(|line| line.ends_with("\tescape.txt")),
        "[{area}] text listing lacks escape.txt:\n{text}"
    );
    assert!(
        text.lines().any(|line| line.ends_with("\tevil.txt")),
        "[{area}] text listing lacks evil.txt:\n{text}"
    );

    // `sub` existed only as a clamped prefix of the hostile raw name: it is not
    // a directory in the VFS, so browsing it is an explicit E_IO.
    let out = browse(&archive, &["--path", "sub", "--json"]);
    assert_cli_error(&out, "E_IO", &format!("{area}/browse-sub"));
    // A parent-bearing browse request clamps to the archive root and lists only
    // archive content.
    let out = browse(&archive, &["--path", "../..", "--json"]);
    let value = ok_json(&out, &format!("{area}/browse-parent"));
    assert_eq!(
        value["entries"].as_array().expect("entries").len(),
        2,
        "[{area}] parent browse request escaped the archive root: {value}"
    );

    // --- cat requests: hostile spellings are normalized before lookup ------
    // `../evil.txt`, `..\evil.txt` -> VFS entry `evil.txt`; `sub/../../escape.txt` -> `escape.txt`.
    for (request, expected) in [
        (EVIL_RAW, EVIL_BODY),
        (WIN_EVIL_RAW, EVIL_BODY),
        (ESCAPE_RAW, ESCAPE_BODY),
    ] {
        let out = run_raw(&["cat", path_arg(&archive), request, "-o", "-"], None);
        assert_success(&out, &format!("{area}/cat-request {request:?}"));
        assert_eq!(out.stdout, expected, "[{area}] cat {request:?} body");
        assert!(
            out.stderr.is_empty(),
            "[{area}] cat {request:?} wrote to stderr:\n{}",
            describe(&out)
        );
    }
    // Absolute and Windows-drive-qualified requests normalize to archive-relative
    // names and miss in this archive: E_IO, empty stdout, never a host read.
    for request in [ABS_RAW, WIN_DRIVE_REQ] {
        let out = run_raw(&["cat", path_arg(&archive), request, "-o", "-"], None);
        assert_cli_error(&out, "E_IO", &format!("{area}/cat-request {request:?}"));
    }
    assert_eq!(
        collect_all_paths(td.path()),
        vec!["hostile.zip".to_string()],
        "[{area}] browse and cat -o - must not write anything"
    );

    // --- explicit -o: bytes land exactly at the requested path, nothing else
    let explicit = td
        .path()
        .join("explicit_out")
        .join("deep")
        .join("chosen.bin");
    let out = run_raw(
        &[
            "cat",
            path_arg(&archive),
            EVIL_RAW,
            "-o",
            path_arg(&explicit),
        ],
        None,
    );
    assert_success(&out, &format!("{area}/cat-explicit"));
    assert_eq!(
        fs::read(&explicit).expect("read explicit output"),
        EVIL_BODY,
        "[{area}] explicit -o content mismatch"
    );
    let mut want = vec![
        "explicit_out".to_string(),
        "explicit_out/deep".to_string(),
        "explicit_out/deep/chosen.bin".to_string(),
        "hostile.zip".to_string(),
    ];
    want.sort();
    assert_eq!(
        collect_all_paths(td.path()),
        want,
        "[{area}] explicit cat created files outside the requested output path"
    );

    // --- default landing: normalized basename inside cwd, never `../evil.txt`
    let cwd = td.path().join("cwd");
    fs::create_dir_all(&cwd).expect("create cwd");
    let out = run_raw(&["cat", path_arg(&archive), WIN_EVIL_RAW], Some(&cwd));
    assert_success(&out, &format!("{area}/cat-default"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(&format!(
            "wrote {} bytes to evil.txt (entry evil.txt)",
            EVIL_BODY.len()
        )),
        "[{area}] unexpected default-landing message: {stdout:?}"
    );
    assert_eq!(
        collect_all_paths(&cwd),
        vec!["evil.txt".to_string()],
        "[{area}] default landing wrote unexpected paths in cwd"
    );
    assert_eq!(
        fs::read(cwd.join("evil.txt")).expect("read default output"),
        EVIL_BODY,
        "[{area}] default landing content mismatch"
    );
    want.push("cwd".to_string());
    want.push("cwd/evil.txt".to_string());
    want.sort();
    assert_eq!(
        collect_all_paths(td.path()),
        want,
        "[{area}] default cat landing escaped its cwd"
    );
    // The shared temp root above the test directory must not receive traversal names either.
    if let Some(temp_root) = td.path().parent() {
        for name in ["evil.txt", "escape.txt"] {
            assert!(
                !temp_root.join(name).exists(),
                "[{area}] traversal name {name} appeared in the shared temp directory"
            );
        }
    }

    // --- extract: strict rejection, zero writes, explicit code in warnings --
    let dest = td.path().join("extract");
    let out = run_raw(
        &[
            "extract",
            path_arg(&archive),
            "-C",
            path_arg(&dest),
            "--json",
        ],
        None,
    );
    assert_eq!(
        out.status.code(),
        Some(3),
        "[{area}/extract] hostile archive must end partial (exit 3), not success or a hard error:\n{}",
        describe(&out)
    );
    let value = json_of(&out, &format!("{area}/extract"));
    assert_eq!(
        value["entries_written"].as_u64(),
        Some(0),
        "[{area}/extract] entries_written: {value}"
    );
    assert_eq!(
        value["entries_skipped"].as_u64(),
        Some(2),
        "[{area}/extract] entries_skipped: {value}"
    );
    assert_eq!(
        value["entries_failed"].as_u64(),
        Some(0),
        "[{area}/extract] entries_failed: {value}"
    );
    assert_eq!(
        value["bytes_written"].as_u64(),
        Some(0),
        "[{area}/extract] bytes_written: {value}"
    );
    let warnings: Vec<&str> = value["warnings"]
        .as_array()
        .expect("warnings array")
        .iter()
        .map(|w| w.as_str().expect("warning string"))
        .collect();
    assert_eq!(warnings.len(), 2, "[{area}/extract] warnings: {value}");
    for warning in &warnings {
        assert!(
            warning.contains("E_SECURITY_PATH_TRAVERSAL"),
            "[{area}/extract] warning lacks E_SECURITY_PATH_TRAVERSAL: {warning:?}"
        );
    }
    for raw in [EVIL_RAW, ESCAPE_RAW] {
        assert!(
            warnings.iter().any(|w| {
                w.contains(&format!("skipped entry '{raw}'"))
                    && w.contains("E_SECURITY_PATH_TRAVERSAL")
            }),
            "[{area}/extract] no traversal warning for {raw:?}: {warnings:?}"
        );
    }
    assert!(
        collect_all_paths(&dest).is_empty(),
        "[{area}/extract] rejected entries left files in the destination: {:?}",
        collect_all_paths(&dest)
    );
    for key in collect_all_paths(td.path()) {
        assert!(
            key == "extract" || want.contains(&key),
            "[{area}/extract] unexpected path after extract: {key}"
        );
    }
    assert_eq!(
        collect_files(td.path()).keys().cloned().collect::<Vec<_>>(),
        vec![
            "cwd/evil.txt".to_string(),
            "explicit_out/deep/chosen.bin".to_string(),
            "hostile.zip".to_string()
        ],
        "[{area}/extract] file set outside the destination changed"
    );

    // --- an archive whose raw names are absolute / Windows-style ------------
    // The VFS normalizes them under the archive root: `/etc/passwd` is the
    // archive's own `etc/passwd` entry, and `cat /etc/passwd` returns its bytes,
    // never a host file. Disk writes use the normalized basename inside cwd.
    let td2 = tempfile::tempdir().expect("tempdir2");
    let abs_zip = td2.path().join("absolute.zip");
    fs::write(
        &abs_zip,
        build_zip(&[
            Entry::stored(ABS_RAW, ABS_BODY.to_vec()),
            Entry::stored(WIN_EVIL_RAW, WIN_EVIL_BODY.to_vec()),
        ]),
    )
    .expect("write absolute-name zip");
    let out = browse(&abs_zip, &["--json"]);
    let value = ok_json(&out, &format!("{area}/abs-root"));
    let got: Vec<(&str, bool)> = value["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| {
            (
                e["path"].as_str().expect("entry.path"),
                e["is_dir"].as_bool().expect("entry.is_dir"),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![("etc", true), ("evil.txt", false)],
        "[{area}/abs-root] normalized root entries: {value}"
    );
    let out = browse(&abs_zip, &["--path", "etc", "--json"]);
    let value = ok_json(&out, &format!("{area}/abs-etc"));
    assert_listing(
        &value,
        &abs_zip,
        "zip",
        "etc",
        &[file("etc/passwd", ABS_BODY)],
        &format!("{area}/abs-etc"),
    );
    let out = run_raw(&["cat", path_arg(&abs_zip), ABS_RAW, "-o", "-"], None);
    assert_success(&out, &format!("{area}/abs-cat-absolute"));
    assert_eq!(
        out.stdout, ABS_BODY,
        "[{area}] cat /etc/passwd must return the archive's own entry, not a host file"
    );
    for request in [WIN_EVIL_RAW, "evil.txt"] {
        let out = run_raw(&["cat", path_arg(&abs_zip), request, "-o", "-"], None);
        assert_success(&out, &format!("{area}/abs-cat {request:?}"));
        assert_eq!(out.stdout, WIN_EVIL_BODY, "[{area}] cat {request:?} body");
    }
    let cwd2 = td2.path().join("cwd");
    fs::create_dir_all(&cwd2).expect("create cwd2");
    let out = run_raw(&["cat", path_arg(&abs_zip), ABS_RAW], Some(&cwd2));
    assert_success(&out, &format!("{area}/abs-default-1"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(&format!(
            "wrote {} bytes to passwd (entry etc/passwd)",
            ABS_BODY.len()
        )),
        "[{area}] unexpected absolute-entry default message: {stdout:?}"
    );
    let out = run_raw(&["cat", path_arg(&abs_zip), WIN_EVIL_RAW], Some(&cwd2));
    assert_success(&out, &format!("{area}/abs-default-2"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(&format!(
            "wrote {} bytes to evil.txt (entry evil.txt)",
            WIN_EVIL_BODY.len()
        )),
        "[{area}] unexpected win-entry default message: {stdout:?}"
    );
    assert_eq!(
        collect_all_paths(&cwd2),
        vec!["evil.txt".to_string(), "passwd".to_string()],
        "[{area}] absolute/win entries must land as basenames inside cwd"
    );
    assert_eq!(
        fs::read(cwd2.join("passwd")).expect("read passwd output"),
        ABS_BODY,
        "[{area}] passwd output mismatch"
    );
    assert_eq!(
        fs::read(cwd2.join("evil.txt")).expect("read evil output"),
        WIN_EVIL_BODY,
        "[{area}] evil output mismatch"
    );
    assert_eq!(
        collect_all_paths(td2.path()),
        vec![
            "absolute.zip".to_string(),
            "cwd".to_string(),
            "cwd/evil.txt".to_string(),
            "cwd/passwd".to_string()
        ],
        "[{area}] absolute-looking entries must not create anything outside cwd"
    );
}
