//! Acceptance tests for F-08 test reports (`tuckvyn test`).
//!
//! Covers:
//! * per-entry results (name / method / encrypted / size / status / error code)
//!   and the summary counters `passed` / `failed` / `skipped` / `unsupported`
//!   in `test --json`;
//! * `--report-json <file>` and `--report-txt <file>` exports that agree with
//!   stdout;
//! * damaged archives where every bad entry is pinpointed by name with a stable
//!   error code, while healthy entries still pass;
//! * encrypted archives: encryption is reported and wrong passwords fail with a
//!   stable code without leaking the password;
//! * verification never writes into the archive directory and honours
//!   cancellation through the service API.

mod common;

use std::fs;
use std::path::Path;

use common::zipgen::{Entry, build_zip, build_zip_with_offsets, crc32};
use common::*;
use serde_json::{Value, json};
use tuckvyn_app::{CancelToken, TestStatus};
use tuckvyn_core::{ArchiveError, FormatId};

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

fn path_str(path: &Path) -> &str {
    path.to_str().expect("fixture path is valid UTF-8")
}

fn parse_report(out: &CliOutput, area: &str) -> Value {
    serde_json::from_str(out.stdout.trim())
        .unwrap_or_else(|e| panic!("[{area}] stdout is not JSON ({e}):\n{}", out.describe()))
}

/// Look up one entry of a parsed report by exact entry name.
fn entry<'a>(report: &'a Value, name: &str, area: &str) -> &'a Value {
    report["entries"]
        .as_array()
        .unwrap_or_else(|| panic!("[{area}] report has no entries array: {report}"))
        .iter()
        .find(|e| e["name"] == json!(name))
        .unwrap_or_else(|| panic!("[{area}] entry {name:?} is missing from the report: {report}"))
}

fn dir_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("read dir")
        .map(|e| {
            e.expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// First `error [E_...]` code printed by the CLI on stderr.
fn first_error_code(stderr: &str) -> Option<String> {
    let start = stderr.find("error [")? + "error [".len();
    let rest = &stderr[start..];
    let end = rest.find(']')?;
    Some(rest[..end].to_string())
}

// ---------------------------------------------------------------------------
// Healthy archive: per-entry fields, counters, read-only behaviour
// ---------------------------------------------------------------------------

#[test]
fn test_json_reports_each_entry_with_method_encryption_size_and_status() {
    let area = "report/json";
    if !cli_ready(area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let archive = td.path().join("healthy.zip");
    let zip_bytes = build_zip(&[
        Entry::stored("alpha.txt", b"hello".to_vec()),
        Entry::stored("docs/", Vec::new()),
        Entry::stored("docs/beta.bin", vec![1u8, 2, 3, 4, 5, 6]),
    ]);
    fs::write(&archive, &zip_bytes).expect("write archive");
    let before = dir_names(td.path());

    let out = run_cli(&["test", path_str(&archive), "--json"], None);
    assert_eq!(out.status, Some(0), "[{area}] {}", out.describe());
    let report = parse_report(&out, area);

    // Summary counters.
    assert_eq!(report["ok"], json!(true), "[{area}] {report}");
    assert_eq!(report["entries_tested"], json!(3), "[{area}] {report}");
    assert_eq!(report["passed"], json!(2), "[{area}] {report}");
    assert_eq!(report["failed"], json!(0), "[{area}] {report}");
    assert_eq!(report["skipped"], json!(1), "[{area}] {report}");
    assert_eq!(report["unsupported"], json!(0), "[{area}] {report}");
    assert_eq!(report["bytes_verified"], json!(11), "[{area}] {report}");
    let entries = report["entries"].as_array().expect("entries array");
    assert_eq!(entries.len(), 3, "[{area}] one result per entry: {report}");

    // Regular stored entry.
    let alpha = entry(&report, "alpha.txt", area);
    assert_eq!(alpha["method"], json!("store"), "[{area}] {alpha}");
    assert_eq!(alpha["encrypted"], json!(false), "[{area}] {alpha}");
    assert_eq!(alpha["encryption"], Value::Null, "[{area}] {alpha}");
    assert_eq!(alpha["size"], json!(5), "[{area}] {alpha}");
    assert_eq!(alpha["status"], json!("passed"), "[{area}] {alpha}");
    assert_eq!(alpha["error_code"], Value::Null, "[{area}] {alpha}");
    assert!(
        alpha["id"].as_u64().is_some(),
        "[{area}] entry id should be numeric: {alpha}"
    );

    // Nested regular entry.
    let beta = entry(&report, "docs/beta.bin", area);
    assert_eq!(beta["method"], json!("store"), "[{area}] {beta}");
    assert_eq!(beta["encrypted"], json!(false), "[{area}] {beta}");
    assert_eq!(beta["size"], json!(6), "[{area}] {beta}");
    assert_eq!(beta["status"], json!("passed"), "[{area}] {beta}");
    assert_eq!(beta["error_code"], Value::Null, "[{area}] {beta}");
    assert_ne!(
        alpha["id"], beta["id"],
        "[{area}] entry ids must be distinct"
    );

    // Directory entry: nothing to verify, counted as skipped, not failed.
    let dir = entry(&report, "docs/", area);
    assert_eq!(dir["status"], json!("skipped"), "[{area}] {dir}");
    assert_eq!(dir["encrypted"], json!(false), "[{area}] {dir}");
    assert_eq!(dir["error_code"], Value::Null, "[{area}] {dir}");
    assert!(
        dir["message"]
            .as_str()
            .is_some_and(|m| m.contains("not a regular file")),
        "[{area}] directory entry should explain why it was skipped: {dir}"
    );

    assert!(
        report["failures"].as_array().is_some_and(|f| f.is_empty()),
        "[{area}] healthy archive has no failures: {report}"
    );

    // Verification never writes: the archive directory is unchanged and the
    // archive bytes are intact.
    assert_eq!(
        before,
        dir_names(td.path()),
        "[{area}] test wrote into the archive directory"
    );
    assert_eq!(
        fs::read(&archive).expect("re-read archive"),
        zip_bytes,
        "[{area}] test modified the archive"
    );
}

// ---------------------------------------------------------------------------
// Reports: stdout and --report-json / --report-txt agree
// ---------------------------------------------------------------------------

#[test]
fn test_failed_report_is_pinpointed_and_exports_agree_with_stdout() {
    let area = "report/exports";
    if !cli_ready(area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let archive = td.path().join("mixed.zip");
    let payload = b"payload".to_vec();
    let zip_bytes = build_zip(&[
        Entry::stored("alpha.txt", b"hello".to_vec()),
        Entry::stored("docs/", Vec::new()),
        Entry::stored("docs/beta.bin", vec![1u8, 2, 3]),
        // Stored with a deliberately wrong CRC so opening the entry fails.
        Entry::stored("docs/bad.txt", payload.clone()).with_crc(crc32(&payload) ^ 1),
    ]);
    fs::write(&archive, &zip_bytes).expect("write archive");
    let reports_dir = td.path().join("reports");
    fs::create_dir_all(&reports_dir).expect("reports dir");
    let json_path = reports_dir.join("r.json");
    let txt_path = reports_dir.join("r.txt");

    // JSON mode + both export files.
    let json_out = run_cli(
        &[
            "test",
            path_str(&archive),
            "--json",
            "--report-json",
            path_str(&json_path),
            "--report-txt",
            path_str(&txt_path),
        ],
        None,
    );
    assert_eq!(
        json_out.status,
        Some(3),
        "[{area}] a failed entry must exit 3:\n{}",
        json_out.describe()
    );
    let report = parse_report(&json_out, area);
    assert_eq!(report["ok"], json!(false), "[{area}] {report}");
    assert_eq!(report["entries_tested"], json!(4), "[{area}] {report}");
    assert_eq!(report["passed"], json!(2), "[{area}] {report}");
    assert_eq!(report["failed"], json!(1), "[{area}] {report}");
    assert_eq!(report["skipped"], json!(1), "[{area}] {report}");
    assert_eq!(report["unsupported"], json!(0), "[{area}] {report}");

    let bad = entry(&report, "docs/bad.txt", area);
    assert_eq!(bad["status"], json!("failed"), "[{area}] {bad}");
    assert_eq!(
        bad["error_code"],
        json!("E_CORRUPT_ARCHIVE"),
        "[{area}] {bad}"
    );
    assert!(
        bad["message"].as_str().is_some_and(|m| !m.is_empty()),
        "[{area}] failed entry should carry a message: {bad}"
    );
    let good = entry(&report, "alpha.txt", area);
    assert_eq!(good["status"], json!("passed"), "[{area}] {good}");
    assert_eq!(good["error_code"], Value::Null, "[{area}] {good}");
    let failures = report["failures"].as_array().expect("failures array");
    assert_eq!(failures.len(), 1, "[{area}] {report}");
    assert_eq!(
        failures[0]["name"],
        json!("docs/bad.txt"),
        "[{area}] {report}"
    );
    assert_eq!(
        failures[0]["code"],
        json!("E_CORRUPT_ARCHIVE"),
        "[{area}] {report}"
    );

    // --report-json file is the same document as --json stdout.
    let exported_json: Value =
        serde_json::from_str(&fs::read_to_string(&json_path).expect("read report json"))
            .expect("exported report json parses");
    assert_eq!(
        exported_json, report,
        "[{area}] --report-json must match the --json stdout document"
    );

    // Plain text mode: same report, printed to stdout, no files unless asked.
    let text_out = run_cli(&["test", path_str(&archive)], None);
    assert_eq!(text_out.status, Some(3), "[{area}] {}", text_out.describe());
    let text = &text_out.stdout;
    assert!(text.contains("Result: FAILED"), "[{area}] {text}");
    assert!(
        text.contains("Entries: 4 tested (2 passed, 1 failed, 1 skipped, 0 unsupported)"),
        "[{area}] {text}"
    );
    // Only the two healthy entries stream bytes (5 + 3); the corrupt entry is
    // rejected at open, before any payload is verified.
    assert!(text.contains("Bytes verified: 8"), "[{area}] {text}");
    assert!(
        text.contains("name\tmethod\tencrypted\tsize\tstatus\terror_code\tmessage"),
        "[{area}] {text}"
    );
    assert!(
        text.contains("alpha.txt\tstore\tno\t5\tpassed\t-\t-"),
        "[{area}] {text}"
    );
    assert!(
        text.contains("docs/\tstore\tno\t0\tskipped\t-\tnot a regular file; nothing to verify"),
        "[{area}] {text}"
    );
    assert!(
        text.contains("docs/bad.txt\tstore\tno\t7\tfailed\tE_CORRUPT_ARCHIVE\t"),
        "[{area}] {text}"
    );
    assert!(text.contains("Failures (1):"), "[{area}] {text}");
    assert!(
        text.contains("  docs/bad.txt [E_CORRUPT_ARCHIVE]: "),
        "[{area}] {text}"
    );
    assert!(text.contains("Warnings: none"), "[{area}] {text}");
    assert!(
        !text.contains("docs/bad.txt\tstore\tno\t7\tfailed\t-\t"),
        "[{area}] a failed entry must carry its error code on the table row: {text}"
    );

    // --report-txt written during the JSON run is byte-identical to the text
    // report printed by the plain run.
    let exported_text = fs::read_to_string(&txt_path).expect("read report txt");
    assert_eq!(
        exported_text, text_out.stdout,
        "[{area}] --report-txt must match the human-readable stdout report"
    );

    // Nothing but the archive itself (and the reports we asked for) exists.
    assert_eq!(
        fs::read(&archive).expect("re-read archive"),
        zip_bytes,
        "[{area}] test modified the archive"
    );
    assert_eq!(
        dir_names(td.path()),
        vec!["mixed.zip".to_string(), "reports".to_string()],
        "[{area}] test must not write next to the archive"
    );
    assert_eq!(
        dir_names(&reports_dir),
        vec!["r.json".to_string(), "r.txt".to_string()],
        "[{area}] only the requested report files may be written"
    );
}

// ---------------------------------------------------------------------------
// Damaged archive: each corrupt entry is located by name, codes are stable
// ---------------------------------------------------------------------------

#[test]
fn corrupt_entries_are_pinpointed_by_name_with_stable_error_codes() {
    let area = "report/corrupt";
    if !cli_ready(area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let (bytes, offsets) = build_zip_with_offsets(&[
        Entry::stored("good-first.txt", b"first".to_vec()),
        // CRC field does not match the stored payload.
        Entry::stored("bad-crc.txt", b"second".to_vec()).with_crc(crc32(b"second") ^ 0xFFFF),
        // Payload byte flipped below: CRC no longer matches the data.
        Entry::stored("bad-data.bin", b"third-payload".to_vec()),
        Entry::stored("good-last.txt", b"last".to_vec()),
    ]);
    let mut damaged = bytes;
    damaged[offsets[2].data] ^= 0xFF;
    let archive = td.path().join("damaged.zip");
    fs::write(&archive, &damaged).expect("write damaged archive");

    for round in 0..2 {
        let out = run_cli(&["test", path_str(&archive), "--json"], None);
        assert_eq!(
            out.status,
            Some(3),
            "[{area}] round {round}: a report with failed entries exits 3:\n{}",
            out.describe()
        );
        let report = parse_report(&out, area);
        assert_eq!(
            report["ok"],
            json!(false),
            "[{area}] round {round}: {report}"
        );
        assert_eq!(report["entries_tested"], json!(4), "[{area}] {report}");
        assert_eq!(report["passed"], json!(2), "[{area}] {report}");
        assert_eq!(report["failed"], json!(2), "[{area}] {report}");
        assert_eq!(report["skipped"], json!(0), "[{area}] {report}");
        assert_eq!(report["unsupported"], json!(0), "[{area}] {report}");

        for good_name in ["good-first.txt", "good-last.txt"] {
            let good = entry(&report, good_name, area);
            assert_eq!(good["status"], json!("passed"), "[{area}] {good}");
            assert_eq!(good["error_code"], Value::Null, "[{area}] {good}");
        }
        let bad_crc = entry(&report, "bad-crc.txt", area);
        assert_eq!(bad_crc["status"], json!("failed"), "[{area}] {bad_crc}");
        assert_eq!(
            bad_crc["error_code"],
            json!("E_CORRUPT_ARCHIVE"),
            "[{area}] CRC mismatch must map to the stable corrupt-archive code: {bad_crc}"
        );
        let bad_data = entry(&report, "bad-data.bin", area);
        assert_eq!(bad_data["status"], json!("failed"), "[{area}] {bad_data}");
        assert_eq!(
            bad_data["error_code"],
            json!("E_CORRUPT_ARCHIVE"),
            "[{area}] flipped payload must map to the stable corrupt-archive code: {bad_data}"
        );

        // The failures summary pinpoints both bad entries by name, not just one.
        let failures = report["failures"].as_array().expect("failures array");
        assert_eq!(failures.len(), 2, "[{area}] round {round}: {report}");
        assert_eq!(
            failures[0]["name"],
            json!("bad-crc.txt"),
            "[{area}] {report}"
        );
        assert_eq!(
            failures[0]["code"],
            json!("E_CORRUPT_ARCHIVE"),
            "[{area}] {report}"
        );
        assert_eq!(
            failures[1]["name"],
            json!("bad-data.bin"),
            "[{area}] {report}"
        );
        assert_eq!(
            failures[1]["code"],
            json!("E_CORRUPT_ARCHIVE"),
            "[{area}] {report}"
        );
    }

    // Text export pinpoints the same entries with their stable codes.
    let txt = td.path().join("damaged.txt");
    let out = run_cli(
        &["test", path_str(&archive), "--report-txt", path_str(&txt)],
        None,
    );
    assert_eq!(out.status, Some(3), "[{area}] {}", out.describe());
    let body = fs::read_to_string(&txt).expect("read damaged.txt");
    assert!(body.contains("Result: FAILED"), "[{area}] {body}");
    assert!(
        body.contains("good-first.txt\tstore\tno\t5\tpassed\t-\t-"),
        "[{area}] {body}"
    );
    assert!(
        body.contains("good-last.txt\tstore\tno\t4\tpassed\t-\t-"),
        "[{area}] {body}"
    );
    assert!(
        body.contains("bad-crc.txt\tstore\tno\t6\tfailed\tE_CORRUPT_ARCHIVE\t"),
        "[{area}] {body}"
    );
    assert!(
        body.contains("bad-data.bin\tstore\tno\t13\tfailed\tE_CORRUPT_ARCHIVE\t"),
        "[{area}] {body}"
    );
    assert!(
        body.contains("  bad-crc.txt [E_CORRUPT_ARCHIVE]: "),
        "[{area}] {body}"
    );
    assert!(
        body.contains("  bad-data.bin [E_CORRUPT_ARCHIVE]: "),
        "[{area}] {body}"
    );
}

// ---------------------------------------------------------------------------
// Fatal errors: stable code on stderr, no report printed, no exports written
// ---------------------------------------------------------------------------

#[test]
fn unreadable_archive_fails_with_a_stable_error_code_and_no_report() {
    let area = "report/unreadable";
    if !cli_ready(area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let archive = td.path().join("garbage.zip");
    fs::write(&archive, b"this is definitely not a zip archive at all").expect("write garbage");
    let json_path = td.path().join("should-not-exist.json");
    let txt_path = td.path().join("should-not-exist.txt");

    let mut codes = Vec::new();
    for round in 0..2 {
        let out = run_cli(
            &[
                "test",
                path_str(&archive),
                "--json",
                "--report-json",
                path_str(&json_path),
                "--report-txt",
                path_str(&txt_path),
            ],
            None,
        );
        assert_eq!(
            out.status,
            Some(1),
            "[{area}] round {round}: unreadable archive is a fatal error:\n{}",
            out.describe()
        );
        assert!(
            out.stdout.trim().is_empty(),
            "[{area}] round {round}: fatal errors must not print a report on stdout:\n{}",
            out.describe()
        );
        let code = first_error_code(&out.stderr).unwrap_or_else(|| {
            panic!(
                "[{area}] round {round}: stderr has no error code:\n{}",
                out.describe()
            )
        });
        assert!(
            matches!(
                code.as_str(),
                "E_CORRUPT_ARCHIVE" | "E_IO" | "E_UNSUPPORTED_FORMAT"
            ),
            "[{area}] round {round}: unexpected error code {code:?}:\n{}",
            out.describe()
        );
        codes.push(code);
    }
    assert_eq!(
        codes[0], codes[1],
        "[{area}] the error code for an unreadable archive must be stable"
    );
    assert!(
        !json_path.exists() && !txt_path.exists(),
        "[{area}] no report files may be written when the archive cannot be probed"
    );
}

// ---------------------------------------------------------------------------
// Encrypted archives: encryption is reported, wrong password fails stably
// ---------------------------------------------------------------------------

#[test]
fn encrypted_archive_report_reports_encryption_and_wrong_password_failure() {
    let area = "report/encrypted";
    if !cli_ready(area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let src = td.path().join("src");
    fs::create_dir_all(&src).expect("src dir");
    fs::write(src.join("secret.txt"), b"top secret payload").expect("write secret.txt");
    let archive = td.path().join("enc.zip");
    let svc = service();
    create_with(&svc, &[src], &archive, FormatId::Zip, Some(PASSWORD), false)
        .expect("create encrypted zip");

    // Correct password: entries are reported as encrypted and pass.
    let out = run_cli(
        &["test", path_str(&archive), "--password", PASSWORD, "--json"],
        None,
    );
    assert_eq!(out.status, Some(0), "[{area}] {}", out.describe());
    let report = parse_report(&out, area);
    assert_eq!(report["ok"], json!(true), "[{area}] {report}");
    assert_eq!(report["failed"], json!(0), "[{area}] {report}");
    let entries = report["entries"].as_array().expect("entries array");
    let secret = entries
        .iter()
        .find(|e| {
            e["name"]
                .as_str()
                .is_some_and(|n| n.ends_with("secret.txt"))
        })
        .unwrap_or_else(|| panic!("[{area}] secret.txt missing from report: {report}"));
    assert_eq!(secret["encrypted"], json!(true), "[{area}] {secret}");
    assert_eq!(secret["encryption"], json!("AES-256"), "[{area}] {secret}");
    assert_eq!(secret["status"], json!("passed"), "[{area}] {secret}");
    assert_eq!(secret["size"], json!(18), "[{area}] {secret}");
    assert_eq!(secret["error_code"], Value::Null, "[{area}] {secret}");
    assert!(
        secret["method"].as_str().is_some_and(|m| !m.is_empty()),
        "[{area}] encrypted entry should still report its compression method: {secret}"
    );

    // Wrong password: the report is not OK, the failure carries a stable code,
    // and neither password appears anywhere in the output.
    let wrong = run_cli(
        &[
            "test",
            path_str(&archive),
            "--password",
            WRONG_PASSWORD,
            "--json",
        ],
        None,
    );
    assert!(
        matches!(wrong.status, Some(1) | Some(3)),
        "[{area}] wrong password must not succeed:\n{}",
        wrong.describe()
    );
    let combined = format!("{}{}", wrong.stdout, wrong.stderr);
    assert!(
        combined.contains("E_WRONG_PASSWORD") || combined.contains("E_CORRUPT_ARCHIVE"),
        "[{area}] wrong password should surface a stable code:\n{combined}"
    );
    assert!(
        !combined.contains(PASSWORD) && !combined.contains(WRONG_PASSWORD),
        "[{area}] the report must never echo a password:\n{combined}"
    );
    if wrong.status == Some(3) {
        let report = parse_report(&wrong, area);
        assert_eq!(report["ok"], json!(false), "[{area}] {report}");
        assert!(
            report["failed"].as_u64().unwrap_or(0) >= 1,
            "[{area}] {report}"
        );
        assert!(
            report["failures"].as_array().is_some_and(|f| !f.is_empty()),
            "[{area}] {report}"
        );
        let secret_name = secret["name"].as_str().expect("entry name");
        let failed = entry(&report, secret_name, area);
        assert_eq!(failed["status"], json!("failed"), "[{area}] {failed}");
        assert_eq!(failed["encrypted"], json!(true), "[{area}] {failed}");
        let code = failed["error_code"].as_str().unwrap_or_default();
        assert!(
            matches!(
                code,
                "E_WRONG_PASSWORD" | "E_CORRUPT_ARCHIVE" | "E_PASSWORD_REQUIRED"
            ),
            "[{area}] wrong-password failure should use a stable error code: {failed}"
        );
    }
}

// ---------------------------------------------------------------------------
// Service API: cancellation and read-only verification
// ---------------------------------------------------------------------------

#[test]
fn testing_honours_cancellation_and_never_writes_to_disk() {
    let area = "report/cancel";
    let td = tempfile::tempdir().expect("tempdir");
    let mut zentries = Vec::new();
    for i in 0..30 {
        zentries.push(Entry::stored(
            &format!("dir/file-{i:02}.txt"),
            format!("payload {i}").into_bytes(),
        ));
    }
    let zip_bytes = build_zip(&zentries);
    let archive = td.path().join("many.zip");
    fs::write(&archive, &zip_bytes).expect("write archive");
    let svc = service();

    // A pre-cancelled token returns Cancelled before opening anything.
    let cancel = CancelToken::new();
    cancel.cancel();
    let err = svc
        .test_archive_with_cancel(&archive, None, &cancel, &mut |_| {})
        .unwrap_err();
    assert!(
        matches!(err, ArchiveError::Cancelled),
        "[{area}] pre-cancelled test pass: {err:?}"
    );

    // Cancelling from the progress callback stops the pass; no partial report
    // is produced.
    let cancel = CancelToken::new();
    let mut progress_events = 0usize;
    let result = svc.test_archive_with_cancel(&archive, None, &cancel, &mut |_p| {
        progress_events += 1;
        cancel.cancel();
    });
    assert!(
        matches!(result, Err(ArchiveError::Cancelled)),
        "[{area}] test pass cancelled from progress: {result:?}"
    );
    assert!(
        progress_events >= 1,
        "[{area}] expected progress events before cancellation"
    );

    // A full pass reports every entry and writes nothing anywhere.
    let before = dir_names(td.path());
    let report = svc
        .test_archive_with_cancel(&archive, None, &CancelToken::new(), &mut |_| {})
        .expect("test pass");
    assert!(report.ok, "[{area}] {}", report.failures.len());
    assert_eq!(report.entries_tested, 30, "[{area}]");
    assert_eq!(report.passed, 30, "[{area}]");
    assert_eq!(report.failed, 0, "[{area}]");
    assert_eq!(report.skipped, 0, "[{area}]");
    assert_eq!(report.unsupported, 0, "[{area}]");
    assert_eq!(report.entries.len(), 30, "[{area}] one result per entry");
    assert!(
        report
            .entries
            .iter()
            .all(|e| e.status == TestStatus::Passed && e.error_code.is_none()),
        "[{area}] every stored entry should pass without an error code"
    );
    assert_eq!(
        before,
        dir_names(td.path()),
        "[{area}] verification must not write into the archive directory"
    );
    assert_eq!(
        fs::read(&archive).expect("re-read archive"),
        zip_bytes,
        "[{area}] verification must not modify the archive"
    );
}
