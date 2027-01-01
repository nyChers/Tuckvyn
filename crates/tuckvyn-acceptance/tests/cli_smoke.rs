//! AC-10 / AC-12: CLI smoke acceptance.
//!
//! The CLI is the contract users actually touch: the exit-code table, the
//! `--json` shapes, flag precedence, and the promise that passwords never show
//! up in output. Every assertion here maps to `crates/tuckvyn-cli` behaviour.
//!
//! Exit codes: 0 ok, 1 operational error (stderr `error [E_*]: ...` or
//! `error: ...` for request-building failures), 2 clap usage error, 3 partial
//! completion (extract with failed/skipped entries, test with ok=false).

mod common;

use std::fs;
use std::path::Path;

use common::*;
use tuckvyn_app::codec_mode;

fn expected_cli_mode() -> &'static str {
    match codec_mode().name() {
        "HighPerformance" => "hp",
        "PureRust" => "rust",
        other => panic!("unexpected codec mode name {other:?}"),
    }
}

/// Skip when the CLI binary cannot even report its version (i.e. the
/// workspace was not built far enough). After A/B/C land this never skips.
fn cli_ready(area: &str) -> bool {
    let out = run_cli(&["version", "--json"], None);
    if !out.success() {
        skip(
            area,
            &format!("CLI binary not runnable yet: {}", out.describe()),
        );
        return false;
    }
    true
}

fn path_arg(p: &Path) -> &str {
    p.to_str().expect("temp paths are UTF-8")
}

fn unwrap_json(out: &CliOutput, value: &serde_json::Value, ctx: &str) -> serde_json::Value {
    if !out.success() {
        panic!("[{ctx}] CLI failed:\n{}", out.describe());
    }
    if value.is_null() {
        panic!(
            "[{ctx}] CLI produced no JSON on stdout:\n{}",
            out.describe()
        );
    }
    value.clone()
}

fn assert_no_secret(out: &CliOutput, secret: &str, ctx: &str) {
    assert!(
        !out.stdout.contains(secret),
        "[{ctx}] the password leaked to stdout:\n{}",
        out.describe()
    );
    assert!(
        !out.stderr.contains(secret),
        "[{ctx}] the password leaked to stderr:\n{}",
        out.describe()
    );
}

/// Build a small source tree and return (src dir, relative expected files).
fn make_source(td: &tempfile::TempDir) -> (std::path::PathBuf, Vec<(String, Vec<u8>)>) {
    let src = td.path().join("src");
    fs::create_dir_all(src.join("sub")).expect("create src/sub");
    let a = b"hello from a.txt\n".to_vec();
    let b = pseudo_random(64 * 1024, 0x51C1);
    fs::write(src.join("a.txt"), &a).expect("write a.txt");
    fs::write(src.join("sub").join("b.bin"), &b).expect("write b.bin");
    (
        src,
        vec![
            ("src/a.txt".to_string(), a),
            ("src/sub/b.bin".to_string(), b),
        ],
    )
}

fn find_entry_id(listing: &serde_json::Value, needle: &str) -> Option<i64> {
    listing["entries"]
        .as_array()?
        .iter()
        .find(|e| {
            e["name"]
                .as_str()
                .map(|n| n.ends_with(needle))
                .unwrap_or(false)
        })
        .and_then(|e| e["id"].as_i64())
}

#[test]
fn version_info_and_formats_reports_agree() {
    let area = "cli/info";
    if !cli_ready(area) {
        return;
    }
    let (version, v) = run_cli_json(&["version", "--json"], None);
    let v = unwrap_json(&version, &v, area);
    let version_text = v["version"].as_str().expect("version string");
    assert!(
        version_text.starts_with("0.1"),
        "[{area}] unexpected version {version_text:?}"
    );
    assert_eq!(
        v["mode"].as_str(),
        Some(expected_cli_mode()),
        "[{area}] CLI mode does not match the codec mode linked into the test binary (set TUCKVYN_CLI_BIN to the same variant)"
    );

    let (info, v) = run_cli_json(&["info", "--json"], None);
    let info = unwrap_json(&info, &v, area);
    assert_eq!(
        info["version"].as_str(),
        Some(version_text),
        "[{area}] version differs between version/info"
    );
    assert_eq!(
        info["mode"].as_str(),
        Some(expected_cli_mode()),
        "[{area}] info mode mismatch"
    );
    let formats = info["formats"].as_array().expect("formats array");
    assert!(!formats.is_empty(), "[{area}] no formats reported");

    let mut seen = std::collections::BTreeSet::new();
    for f in formats {
        for key in [
            "id",
            "display_name",
            "can_read",
            "can_write",
            "read_methods",
            "write_methods",
            "encryption",
        ] {
            assert!(
                !f[key].is_null(),
                "[{area}] format entry {f} is missing key {key:?}"
            );
        }
        let id = f["id"].as_str().expect("format id");
        assert!(
            seen.insert(id.to_string()),
            "[{area}] format {id:?} listed twice"
        );
    }
    for required in ["zip", "tar", "7z"] {
        assert!(
            seen.contains(required),
            "[{area}] format {required:?} missing from `info --json`: {seen:?}"
        );
    }
    // ZIP must advertise read+write+AES-256 once the providers are in.
    let zip = formats
        .iter()
        .find(|f| f["id"] == "zip")
        .expect("zip entry");
    assert_eq!(
        zip["can_read"].as_bool(),
        Some(true),
        "[{area}] zip cannot read"
    );
    assert_eq!(
        zip["can_write"].as_bool(),
        Some(true),
        "[{area}] zip cannot write"
    );
    assert_eq!(
        zip["encryption"].as_bool(),
        Some(true),
        "[{area}] zip does not advertise AES-256 encryption"
    );

    // `formats --json` is the same table.
    let (fmt_out, v) = run_cli_json(&["formats", "--json"], None);
    let fmts = unwrap_json(&fmt_out, &v, area);
    let fmt_list = fmts["formats"].as_array().expect("formats array");
    assert_eq!(
        fmt_list.len(),
        formats.len(),
        "[{area}] `formats` and `info` disagree on format count"
    );

    // Plain-text info still works.
    let plain = run_cli(&["info"], None);
    assert!(
        plain.success(),
        "[{area}] `info` failed: {}",
        plain.describe()
    );
    assert!(
        plain.stdout.starts_with("tuckvyn "),
        "[{area}] plain info output unexpected: {}",
        plain.stdout
    );
}

#[test]
fn json_roundtrip_create_list_info_test_extract() {
    let area = "cli/roundtrip";
    if !cli_ready(area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let (src, expected) = make_source(&td);
    let archive = td.path().join("roundtrip.zip");
    let dest = td.path().join("extracted");

    // create --json
    let out = run_cli(
        &["create", path_arg(&src), "-o", path_arg(&archive), "--json"],
        None,
    );
    let value = unwrap_json(
        &out,
        &serde_json::from_str::<serde_json::Value>(&out.stdout).unwrap_or_default(),
        area,
    );
    assert_eq!(
        value["format"].as_str(),
        Some("zip"),
        "[{area}] create format"
    );
    assert!(
        value["entries"].as_u64().unwrap_or(0) >= 2,
        "[{area}] create entries: {value}"
    );
    assert!(
        value["bytes_in"].as_u64().unwrap_or(0)
            >= expected.iter().map(|(_, b)| b.len() as u64).sum::<u64>(),
        "[{area}] bytes_in too small: {value}"
    );
    assert!(
        value["bytes_out"].as_u64().unwrap_or(0) > 0,
        "[{area}] bytes_out: {value}"
    );
    assert!(
        value["warnings"].is_array(),
        "[{area}] create warnings not an array"
    );
    assert!(archive.is_file(), "[{area}] archive not created");

    // list --json
    let (lst_out, lst_raw) = run_cli_json(&["list", path_arg(&archive), "--json"], None);
    let listing = unwrap_json(&lst_out, &lst_raw, area);
    let entries = listing["entries"].as_array().expect("entries array");
    // The archived source is a directory, so the archive describes both the
    // directory entries and the two files (`src` and `src/sub` are entries too).
    assert_eq!(
        entries.len(),
        4,
        "[{area}] expected 2 file entries and 2 directory entries, got {entries:?}"
    );
    let mut file_entries = 0usize;
    let mut dir_entries = 0usize;
    for e in entries {
        for key in [
            "id",
            "name",
            "kind",
            "size",
            "compressed_size",
            "method",
            "encrypted",
        ] {
            assert!(
                e.get(key).is_some(),
                "[{area}] list entry {e} missing key {key:?}"
            );
        }
        match e["kind"].as_str() {
            Some("file") => file_entries += 1,
            Some("dir") => dir_entries += 1,
            other => panic!("[{area}] unexpected kind {other:?} in {e}"),
        }
    }
    assert_eq!(file_entries, 2, "[{area}] file entry count");
    assert_eq!(dir_entries, 2, "[{area}] directory entry count");
    let names: Vec<&str> = entries.iter().filter_map(|e| e["name"].as_str()).collect();
    assert!(
        names.iter().any(|n| n.ends_with("a.txt")),
        "[{area}] a.txt missing from list: {names:?}"
    );
    assert!(
        names.iter().any(|n| n.ends_with("b.bin")),
        "[{area}] b.bin missing from list: {names:?}"
    );
    assert!(
        entries.iter().all(|e| e["encrypted"].is_null()),
        "[{area}] plain archive entry marked encrypted"
    );

    // info <archive> --json
    let (info_out, info_raw) = run_cli_json(&["info", path_arg(&archive), "--json"], None);
    let info = unwrap_json(&info_out, &info_raw, area);
    assert_eq!(info["format"].as_str(), Some("zip"), "[{area}] info format");
    assert_eq!(
        info["entries"].as_u64(),
        Some(entries.len() as u64),
        "[{area}] info entries count"
    );
    assert_eq!(info["files"].as_u64(), Some(2), "[{area}] info files count");
    assert_eq!(
        info["directories"].as_u64(),
        Some(2),
        "[{area}] info directories count"
    );
    assert_eq!(info["links"].as_u64(), Some(0), "[{area}] info links count");
    assert_eq!(
        info["encrypted"].as_u64(),
        Some(0),
        "[{area}] info encrypted count"
    );
    assert!(
        info["total_size"].as_u64().unwrap_or(0) > 0,
        "[{area}] info total_size"
    );
    assert_eq!(
        info["archive"].as_str(),
        Some(path_arg(&archive)),
        "[{area}] info archive path"
    );

    // test --json
    let (test_out, test_raw) = run_cli_json(&["test", path_arg(&archive), "--json"], None);
    let report = unwrap_json(&test_out, &test_raw, area);
    assert_eq!(
        report["ok"].as_bool(),
        Some(true),
        "[{area}] test not ok: {report}"
    );
    assert!(
        report["entries_tested"].as_u64().unwrap_or(0) >= 2,
        "[{area}] entries_tested: {report}"
    );
    assert!(
        report["bytes_verified"].as_u64().unwrap_or(0)
            >= expected.iter().map(|(_, b)| b.len() as u64).sum::<u64>(),
        "[{area}] bytes_verified: {report}"
    );
    assert_eq!(
        report["failures"].as_array().map(|a| a.len()),
        Some(0),
        "[{area}] unexpected failures: {report}"
    );

    // extract --json (into a fresh directory; parent may not exist)
    let out = run_cli(
        &[
            "extract",
            path_arg(&archive),
            "-C",
            path_arg(&dest),
            "--json",
        ],
        None,
    );
    let value = unwrap_json(
        &out,
        &serde_json::from_str::<serde_json::Value>(&out.stdout).unwrap_or_default(),
        area,
    );
    // entries_written counts every written entry, directory entries included.
    assert_eq!(
        value["entries_written"].as_u64(),
        Some(4),
        "[{area}] entries_written: {value}"
    );
    assert_eq!(
        value["entries_failed"].as_u64(),
        Some(0),
        "[{area}] entries_failed: {value}"
    );
    assert_eq!(
        value["entries_skipped"].as_u64(),
        Some(0),
        "[{area}] entries_skipped: {value}"
    );
    assert_eq!(
        value["warnings"].as_array().map(|a| a.len()),
        Some(0),
        "[{area}] unexpected warnings: {value}"
    );
    let files = collect_files(&dest);
    assert_eq!(
        files.len(),
        expected.len(),
        "[{area}] extracted files: {:?}",
        files.keys().collect::<Vec<_>>()
    );
    for (rel, bytes) in &expected {
        let got = files.get(rel).unwrap_or_else(|| {
            panic!(
                "[{area}] extracted file for {rel} missing; have {:?}",
                files.keys().collect::<Vec<_>>()
            )
        });
        assert_eq!(got, bytes, "[{area}] bytes differ for {rel}");
    }
    assert_no_temp_leftovers(&dest, area);

    // Plain extract output on a second run must respect --conflict fail.
    let second = run_cli(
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
        second.status,
        Some(3),
        "[{area}] re-extracting into a populated dir should exit 3 (partial): {}",
        second.describe()
    );
    let v: serde_json::Value =
        serde_json::from_str(&second.stdout).expect("JSON on partial extract");
    assert!(
        v["entries_failed"].as_u64().unwrap_or(0) >= 2,
        "[{area}] conflict count: {v}"
    );
    assert!(
        !v["warnings"]
            .as_array()
            .map(|a| a.is_empty())
            .unwrap_or(true),
        "[{area}] conflicts reported no warnings: {v}"
    );
    for (rel, bytes) in &expected {
        let key = dest.join(rel);
        assert_eq!(
            fs::read(&key).expect("existing file"),
            *bytes,
            "[{area}] existing file changed under Fail policy"
        );
    }
}

#[test]
fn conflict_policies_and_only_selection_via_cli() {
    let area = "cli/conflict";
    if !cli_ready(area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let (src, expected) = make_source(&td);
    let archive = td.path().join("c.zip");
    let created = run_cli(
        &["create", path_arg(&src), "-o", path_arg(&archive), "--json"],
        None,
    );
    assert!(
        created.success(),
        "[{area}] create failed: {}",
        created.describe()
    );

    let original = b"user's pre-existing content\n";
    let archive_a = &expected
        .iter()
        .find(|(name, _)| name.ends_with("a.txt"))
        .unwrap()
        .1;

    // rename: keep original, write a second copy under a free name
    let dest = td.path().join("rename-dest");
    fs::create_dir_all(dest.join("src")).expect("create dest");
    fs::write(dest.join("src").join("a.txt"), original).expect("pre-existing");
    let out = run_cli(
        &[
            "extract",
            path_arg(&archive),
            "-C",
            path_arg(&dest),
            "--conflict",
            "rename",
            "--json",
        ],
        None,
    );
    let v = unwrap_json(
        &out,
        &serde_json::from_str::<serde_json::Value>(&out.stdout).unwrap_or_default(),
        area,
    );
    // A successful rename is not required to warn: the entry was written, not
    // failed. What matters is that neither entry failed and the original file
    // survived untouched next to exactly one renamed copy of the payload.
    assert_eq!(
        v["entries_failed"].as_u64(),
        Some(0),
        "[{area}] rename reported failures: {v}"
    );
    assert_eq!(
        fs::read(dest.join("src").join("a.txt")).expect("read original"),
        original,
        "[{area}] rename modified the original"
    );
    let files = collect_files(&dest);
    let renamed: Vec<_> = files
        .iter()
        .filter(|(n, _)| n.contains("a (") && n.ends_with(".txt"))
        .collect();
    assert_eq!(
        renamed.len(),
        1,
        "[{area}] expected one renamed copy, have {:?}",
        files.keys().collect::<Vec<_>>()
    );
    assert_eq!(
        renamed[0].1.as_slice(),
        archive_a.as_slice(),
        "[{area}] renamed copy content wrong"
    );

    // overwrite: replace original
    let dest = td.path().join("overwrite-dest");
    fs::create_dir_all(dest.join("src")).expect("create dest");
    fs::write(dest.join("src").join("a.txt"), original).expect("pre-existing");
    let out = run_cli(
        &[
            "extract",
            path_arg(&archive),
            "-C",
            path_arg(&dest),
            "--conflict",
            "overwrite",
            "--json",
        ],
        None,
    );
    let v = unwrap_json(
        &out,
        &serde_json::from_str::<serde_json::Value>(&out.stdout).unwrap_or_default(),
        area,
    );
    assert_eq!(
        v["entries_failed"].as_u64(),
        Some(0),
        "[{area}] overwrite reported failures: {v}"
    );
    assert_eq!(
        fs::read(dest.join("src").join("a.txt")).expect("read"),
        *archive_a,
        "[{area}] overwrite did not replace the file"
    );

    // --only: extract a single entry by ID
    let (lst_out, lst_raw) = run_cli_json(&["list", path_arg(&archive), "--json"], None);
    let listing = unwrap_json(&lst_out, &lst_raw, area);
    let id = find_entry_id(&listing, "b.bin").expect("b.bin entry id");
    let dest = td.path().join("only-dest");
    let out = run_cli(
        &[
            "extract",
            path_arg(&archive),
            "-C",
            path_arg(&dest),
            "--only",
            &id.to_string(),
            "--json",
        ],
        None,
    );
    let v = unwrap_json(
        &out,
        &serde_json::from_str::<serde_json::Value>(&out.stdout).unwrap_or_default(),
        area,
    );
    assert_eq!(
        v["entries_written"].as_u64(),
        Some(1),
        "[{area}] --only wrote more than one entry: {v}"
    );
    let files = collect_files(&dest);
    assert_eq!(
        files.len(),
        1,
        "[{area}] --only left extra files: {:?}",
        files.keys().collect::<Vec<_>>()
    );
    assert!(
        files.keys().next().unwrap().ends_with("b.bin"),
        "[{area}] --only extracted the wrong entry: {:?}",
        files.keys().collect::<Vec<_>>()
    );

    // An unknown --only id selects nothing: the run must not extract anything
    // and must not crash. (The current CLI treats unknown ids as a filter miss
    // and exits 0 with all counters at zero; an error exit is also acceptable
    // as long as it is clean and nothing was written.)
    let bad_dest = td.path().join("bad-only");
    let out = run_cli(
        &[
            "extract",
            path_arg(&archive),
            "-C",
            path_arg(&bad_dest),
            "--only",
            "999999",
        ],
        None,
    );
    if !out.success() {
        assert!(
            out.stderr.contains("error ["),
            "[{area}] missing error code prefix: {}",
            out.describe()
        );
    }
    let wrote = collect_files(&bad_dest);
    assert!(
        wrote.is_empty(),
        "[{area}] unknown --only id extracted files: {:?} ({})",
        wrote.keys().collect::<Vec<_>>(),
        out.describe()
    );
}

#[test]
fn exit_code_table_and_error_rendering() {
    let area = "cli/exit-codes";
    if !cli_ready(area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let (src, _) = make_source(&td);
    let archive = td.path().join("e.zip");
    assert!(run_cli(&["create", path_arg(&src), "-o", path_arg(&archive)], None).success());

    // clap usage error -> 2
    let out = run_cli(&["create", path_arg(&src)], None);
    assert_eq!(
        out.status,
        Some(2),
        "[{area}] missing -o must be a clap usage error: {}",
        out.describe()
    );
    let out = run_cli(&["list"], None);
    assert_eq!(
        out.status,
        Some(2),
        "[{area}] missing archive must be a clap usage error: {}",
        out.describe()
    );
    let out = run_cli(
        &["extract", path_arg(&archive), "--conflict", "bogus"],
        None,
    );
    assert_eq!(
        out.status,
        Some(1),
        "[{area}] unknown conflict policy is a request error (exit 1), got: {}",
        out.describe()
    );
    assert!(
        out.stderr.starts_with("error: "),
        "[{area}] request error should render as `error: ...`: {}",
        out.describe()
    );

    // create existing archive without --overwrite -> 1 with E_CONFLICT
    let before = fs::read(&archive).expect("read archive");
    let out = run_cli(&["create", path_arg(&src), "-o", path_arg(&archive)], None);
    assert_eq!(
        out.status,
        Some(1),
        "[{area}] existing archive without --overwrite: {}",
        out.describe()
    );
    assert!(
        out.stderr.contains("error [E_CONFLICT]"),
        "[{area}] expected E_CONFLICT, got: {}",
        out.describe()
    );
    assert_eq!(
        fs::read(&archive).expect("read archive"),
        before,
        "[{area}] refused create changed the archive"
    );
    // ... and --overwrite succeeds
    let out = run_cli(
        &[
            "create",
            path_arg(&src),
            "-o",
            path_arg(&archive),
            "--overwrite",
        ],
        None,
    );
    assert!(
        out.success(),
        "[{area}] --overwrite failed: {}",
        out.describe()
    );

    // missing archive -> 1 with a stable E_* code
    let out = run_cli(
        &["list", path_arg(&td.path().join("does-not-exist.zip"))],
        None,
    );
    assert_eq!(
        out.status,
        Some(1),
        "[{area}] list missing file: {}",
        out.describe()
    );
    assert!(
        out.stderr.contains("error [E_"),
        "[{area}] missing E_* code: {}",
        out.describe()
    );

    // garbage input -> 1 with a stable E_* code
    let garbage = td.path().join("garbage.zip");
    fs::write(&garbage, b"not an archive").expect("write garbage");
    let out = run_cli(&["list", path_arg(&garbage)], None);
    assert_eq!(
        out.status,
        Some(1),
        "[{area}] list garbage: {}",
        out.describe()
    );
    assert!(
        out.stderr.contains("error [E_"),
        "[{area}] missing E_* code: {}",
        out.describe()
    );
    let out = run_cli(
        &[
            "extract",
            path_arg(&garbage),
            "-C",
            path_arg(&td.path().join("g")),
        ],
        None,
    );
    assert_eq!(
        out.status,
        Some(1),
        "[{area}] extract garbage: {}",
        out.describe()
    );

    // unknown format name -> request error (exit 1)
    let out = run_cli(
        &[
            "create",
            path_arg(&src),
            "-o",
            path_arg(&td.path().join("x.zip")),
            "-f",
            "bogus",
        ],
        None,
    );
    assert_eq!(
        out.status,
        Some(1),
        "[{area}] unknown format: {}",
        out.describe()
    );
    assert!(
        out.stderr.starts_with("error: "),
        "[{area}] unexpected render: {}",
        out.describe()
    );
    // un-inferrable output extension -> request error (exit 1)
    let out = run_cli(
        &[
            "create",
            path_arg(&src),
            "-o",
            path_arg(&td.path().join("x.unknownext")),
        ],
        None,
    );
    assert_eq!(
        out.status,
        Some(1),
        "[{area}] un-inferrable format: {}",
        out.describe()
    );

    // unknown subcommand -> clap 2
    let out = run_cli(&["frobnicate"], None);
    assert_eq!(
        out.status,
        Some(2),
        "[{area}] unknown subcommand: {}",
        out.describe()
    );

    // format inference and explicit format on create; check via info --json
    let tgz = td.path().join("inferred.tar.gz");
    let out = run_cli(&["create", path_arg(&src), "-o", path_arg(&tgz)], None);
    assert!(
        out.success(),
        "[{area}] create inferred .tar.gz failed: {}",
        out.describe()
    );
    let (info_out, raw) = run_cli_json(&["info", path_arg(&tgz), "--json"], None);
    let info = unwrap_json(&info_out, &raw, area);
    assert_eq!(
        info["format"].as_str(),
        Some("tar.gz"),
        "[{area}] longest-suffix inference: {info}"
    );
    let explicit = td.path().join("explicit.bin");
    let out = run_cli(
        &[
            "create",
            path_arg(&src),
            "-o",
            path_arg(&explicit),
            "-f",
            "zip",
        ],
        None,
    );
    assert!(
        out.success(),
        "[{area}] create with explicit format failed: {}",
        out.describe()
    );
    let (info_out, raw) = run_cli_json(&["info", path_arg(&explicit), "--json"], None);
    let info = unwrap_json(&info_out, &raw, area);
    assert_eq!(
        info["format"].as_str(),
        Some("zip"),
        "[{area}] explicit format: {info}"
    );
}

#[test]
fn passwords_via_flag_stdin_env_and_never_printed() {
    let area = "cli/password";
    if !cli_ready(area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let (src, expected) = make_source(&td);
    let archive = td.path().join("secret.zip");

    // --password
    let out = run_cli(
        &[
            "create",
            path_arg(&src),
            "-o",
            path_arg(&archive),
            "--password",
            PASSWORD,
            "--json",
        ],
        None,
    );
    assert!(
        out.success(),
        "[{area}] encrypted create failed: {}",
        out.describe()
    );
    assert_no_secret(&out, PASSWORD, area);
    let created: serde_json::Value = serde_json::from_str(&out.stdout).expect("create json");
    assert!(
        created["entries"].as_u64().unwrap_or(0) >= 2,
        "[{area}] encrypted create entries: {created}"
    );

    // anywhere in the pipeline the password must not leak
    let all_flag = run_cli(
        &["list", path_arg(&archive), "--password", PASSWORD, "--json"],
        None,
    );
    assert!(
        all_flag.success(),
        "[{area}] list with --password failed: {}",
        all_flag.describe()
    );
    assert_no_secret(&all_flag, PASSWORD, area);

    // list without password: must refuse or list metadata as encrypted
    let out = run_cli(&["list", path_arg(&archive), "--json"], None);
    assert_no_secret(&out, PASSWORD, area);
    if out.success() {
        let v: serde_json::Value = serde_json::from_str(&out.stdout).expect("list json");
        let entries = v["entries"].as_array().expect("entries");
        assert!(
            !entries.is_empty(),
            "[{area}] encrypted archive listed no entries"
        );
        let mut files_seen = 0usize;
        for e in entries {
            // ZIP directory entries carry no data and are stored unencrypted;
            // only file entries must carry the AES marker.
            if e["kind"].as_str() != Some("file") {
                continue;
            }
            files_seen += 1;
            assert!(
                e["encrypted"].is_string(),
                "[{area}] entry {e} listed without encryption marker"
            );
            assert!(
                e["encrypted"]
                    .as_str()
                    .unwrap()
                    .to_ascii_lowercase()
                    .contains("aes"),
                "[{area}] entry {e} not marked AES"
            );
        }
        assert!(
            files_seen >= 1,
            "[{area}] encrypted archive listed no file entries: {v}"
        );
    } else {
        assert_eq!(
            out.status,
            Some(1),
            "[{area}] list without password should exit 1: {}",
            out.describe()
        );
        assert!(
            out.stderr.contains("error [E_"),
            "[{area}] missing code: {}",
            out.describe()
        );
    }

    // --password-stdin
    let out = run_cli(
        &["list", path_arg(&archive), "--password-stdin", "--json"],
        Some(&format!("{PASSWORD}\n")),
    );
    assert!(
        out.success(),
        "[{area}] list with --password-stdin failed: {}",
        out.describe()
    );
    assert_no_secret(&out, PASSWORD, area);

    // TUCKUYN_PASSWORD env
    let env_out = run_cli_env(
        &["list", path_arg(&archive), "--json"],
        None,
        &[("TUCKUYN_PASSWORD", PASSWORD)],
    );
    assert!(
        env_out.success(),
        "[{area}] list with TUCKUYN_PASSWORD failed: {}",
        env_out.describe()
    );
    assert_no_secret(&env_out, PASSWORD, area);

    // --password and --password-stdin together: clap conflict -> 2
    let out = run_cli(
        &[
            "list",
            path_arg(&archive),
            "--password",
            "x",
            "--password-stdin",
        ],
        Some("y\n"),
    );
    assert_eq!(
        out.status,
        Some(2),
        "[{area}] --password with --password-stdin should be a usage error: {}",
        out.describe()
    );

    // without password / wrong password: exit 1, nothing written
    for (label, args) in [
        (
            "no-password",
            vec!["extract", path_arg(&archive), "-C", "PLACEHOLDER"],
        ),
        (
            "wrong-password",
            vec![
                "extract",
                path_arg(&archive),
                "-C",
                "PLACEHOLDER",
                "--password",
                WRONG_PASSWORD,
            ],
        ),
    ] {
        let dest = td.path().join(format!("dest-{label}"));
        let args: Vec<&str> = args
            .iter()
            .map(|a| {
                if *a == "PLACEHOLDER" {
                    path_arg(&dest)
                } else {
                    *a
                }
            })
            .collect();
        let out = run_cli(&args, None);
        assert_eq!(
            out.status,
            Some(1),
            "[{area}] {label} extract should fail with exit 1: {}",
            out.describe()
        );
        assert!(
            out.stderr.contains("error [E_"),
            "[{area}] {label} missing error code: {}",
            out.describe()
        );
        assert_no_secret(&out, PASSWORD, area);
        assert!(
            collect_files(&dest).is_empty(),
            "[{area}] {label} extract left files: {:?}",
            collect_files(&dest).keys().collect::<Vec<_>>()
        );
        assert_no_temp_leftovers(&dest, &format!("{area}/{label}"));
    }

    // 7z data-encrypted archive (readable header): DEF-01 regression. A
    // missing or wrong password must be fatal at extract time (exit 1 with
    // the structured code) and must leave no file or subdirectory behind.
    let sevenz = td.path().join("secret.7z");
    let out = run_cli(
        &[
            "create",
            path_arg(&src),
            "-o",
            path_arg(&sevenz),
            "--password",
            PASSWORD,
            "--json",
        ],
        None,
    );
    assert!(
        out.success(),
        "[{area}] encrypted 7z create failed: {}",
        out.describe()
    );
    assert_no_secret(&out, PASSWORD, area);
    for (label, expected_code, args) in [
        (
            "7z-no-password",
            "E_PASSWORD_REQUIRED",
            vec!["extract", path_arg(&sevenz), "-C", "PLACEHOLDER"],
        ),
        (
            "7z-wrong-password",
            "E_WRONG_PASSWORD",
            vec![
                "extract",
                path_arg(&sevenz),
                "-C",
                "PLACEHOLDER",
                "--password",
                WRONG_PASSWORD,
            ],
        ),
    ] {
        let dest = td.path().join(format!("dest-{label}"));
        let args: Vec<&str> = args
            .iter()
            .map(|a| {
                if *a == "PLACEHOLDER" {
                    path_arg(&dest)
                } else {
                    *a
                }
            })
            .collect();
        let out = run_cli(&args, None);
        assert_eq!(
            out.status,
            Some(1),
            "[{area}] {label} extract should fail with exit 1: {}",
            out.describe()
        );
        assert!(
            out.stderr.contains(&format!("error [{expected_code}]")),
            "[{area}] {label} missing error code {expected_code}: {}",
            out.describe()
        );
        assert_no_secret(&out, PASSWORD, area);
        assert_no_secret(&out, WRONG_PASSWORD, area);
        assert!(
            collect_all_paths(&dest).is_empty(),
            "[{area}] {label} extract left entries: {:?}",
            collect_all_paths(&dest)
        );
    }

    // wrong password on test: exit 3 with ok=false (or exit 1 if the tool treats it as fatal)
    let out = run_cli(
        &[
            "test",
            path_arg(&archive),
            "--password",
            WRONG_PASSWORD,
            "--json",
        ],
        None,
    );
    assert_no_secret(&out, WRONG_PASSWORD, area);
    assert!(
        out.status == Some(3) || out.status == Some(1),
        "[{area}] wrong-password test should be a failure: {}",
        out.describe()
    );
    if let Some(3) = out.status {
        let v: serde_json::Value = serde_json::from_str(&out.stdout).expect("test json");
        assert_eq!(
            v["ok"].as_bool(),
            Some(false),
            "[{area}] wrong-password test reported ok=true: {v}"
        );
    }

    // right password: test succeeds, extract round-trips
    let out = run_cli(
        &["test", path_arg(&archive), "--password", PASSWORD, "--json"],
        None,
    );
    assert!(
        out.success(),
        "[{area}] test with right password failed: {}",
        out.describe()
    );
    assert_no_secret(&out, PASSWORD, area);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).expect("test json");
    assert_eq!(v["ok"].as_bool(), Some(true), "[{area}] test not ok: {v}");
    assert_eq!(
        v["failures"].as_array().map(|a| a.len()),
        Some(0),
        "[{area}] failures: {v}"
    );

    let dest = td.path().join("dest-ok");
    let out = run_cli(
        &[
            "extract",
            path_arg(&archive),
            "-C",
            path_arg(&dest),
            "--password",
            PASSWORD,
            "--json",
        ],
        None,
    );
    assert!(
        out.success(),
        "[{area}] extract with right password failed: {}",
        out.describe()
    );
    assert_no_secret(&out, PASSWORD, area);
    let files = collect_files(&dest);
    assert_eq!(
        files.len(),
        expected.len(),
        "[{area}] extracted file count: {:?}",
        files.keys().collect::<Vec<_>>()
    );
    for (rel, bytes) in &expected {
        let got = files.get(rel).unwrap_or_else(|| {
            panic!(
                "[{area}] extracted file for {rel} missing; have {:?}",
                files.keys().collect::<Vec<_>>()
            )
        });
        assert_eq!(got, bytes, "[{area}] extracted bytes differ for {rel}");
    }

    // Password on a format that cannot encrypt -> explicit unsupported error.
    let tgz = td.path().join("encrypted-unsupported.tar.gz");
    let out = run_cli(
        &[
            "create",
            path_arg(&src),
            "-o",
            path_arg(&tgz),
            "--password",
            PASSWORD,
            "--json",
        ],
        None,
    );
    assert_eq!(
        out.status,
        Some(1),
        "[{area}] encrypting tar.gz should fail: {}",
        out.describe()
    );
    assert!(
        out.stderr.contains("E_UNSUPPORTED"),
        "[{area}] expected E_UNSUPPORTED*, got: {}",
        out.describe()
    );
    assert_no_secret(&out, PASSWORD, area);
    assert!(
        !tgz.exists(),
        "[{area}] failed encrypted create left an archive behind"
    );
}
