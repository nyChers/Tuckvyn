//! Rendering of archive verification reports (F-08).
//!
//! [`report_json`] is the document printed by `tuckvyn test --json` and
//! written by `--report-json`; [`report_text`] is the human-readable report
//! printed by `tuckvyn test` and written by `--report-txt`. Both are pure
//! functions of a [`TestReport`], so stdout and exported files always agree.

use std::path::Path;

use serde_json::{Value, json};
use tuckvyn_app::TestReport;

/// Stable JSON document for `test --json` and `--report-json`.
///
/// The pre-existing summary fields (`ok`, `entries_tested`, `bytes_verified`,
/// `failures`, `warnings`) keep their names and shapes; v0.3 adds the
/// per-entry `entries` array and the `passed` / `failed` / `skipped` /
/// `unsupported` counters. The archive-level `encoding`, `encoding_source`
/// and (for automatic detection) `encoding_confidence` fields describe how
/// entry names were decoded.
pub fn report_json(report: &TestReport) -> Value {
    let failures: Vec<Value> = report
        .failures
        .iter()
        .map(|f| {
            json!({
                "name": f.name,
                "code": f.code,
                "message": f.message,
            })
        })
        .collect();
    let entries: Vec<Value> = report
        .entries
        .iter()
        .map(|e| {
            json!({
                "id": e.id,
                "name": e.name,
                "method": e.method,
                "encrypted": e.encrypted,
                "encryption": e.encryption,
                "size": e.size,
                "status": e.status.as_str(),
                "error_code": e.error_code,
                "message": e.message,
            })
        })
        .collect();
    let mut value = json!({
        "ok": report.ok,
        "entries_tested": report.entries_tested,
        "bytes_verified": report.bytes_verified,
        "passed": report.passed,
        "failed": report.failed,
        "skipped": report.skipped,
        "unsupported": report.unsupported,
        "entries": entries,
        "failures": failures,
        "warnings": report.warnings,
    });
    match &report.encoding {
        Some(summary) => {
            value["encoding"] = json!(summary.encoding.name());
            value["encoding_source"] = json!(summary.source.label());
            if let Some(confidence) = summary.confidence() {
                value["encoding_confidence"] = json!(confidence);
            }
        }
        None => {
            value["encoding"] = Value::Null;
            value["encoding_source"] = Value::Null;
        }
    }
    value
}

/// A single tab-separated cell: control characters are escaped so an entry
/// name containing tabs or newlines can never break the table layout.
fn cell(value: &str) -> String {
    let escaped = crate::printable(value);
    if escaped.is_empty() {
        "-".to_string()
    } else {
        escaped
    }
}

fn option_cell(value: Option<&str>) -> String {
    match value {
        Some(v) => cell(v),
        None => "-".to_string(),
    }
}

/// Human-readable report printed by `tuckvyn test` and written by
/// `--report-txt`: one result line per entry (name, method, encryption, size,
/// status, error code, message) followed by summary and failure sections.
pub fn report_text(archive: &Path, report: &TestReport) -> String {
    let mut out = String::new();
    out.push_str("Tuckvyn archive test report\n");
    out.push_str(&format!(
        "Archive: {}\n",
        printable(&archive.display().to_string())
    ));
    out.push_str(&format!(
        "Result: {}\n",
        if report.ok { "OK" } else { "FAILED" }
    ));
    if let Some(summary) = &report.encoding {
        out.push_str(&format!(
            "Encoding: {} ({}{})\n",
            summary.encoding.name(),
            summary.source.label(),
            summary
                .confidence()
                .map(|confidence| format!(" {confidence}%"))
                .unwrap_or_default()
        ));
    }
    out.push_str(&format!(
        "Entries: {} tested ({} passed, {} failed, {} skipped, {} unsupported)\n",
        report.entries_tested, report.passed, report.failed, report.skipped, report.unsupported
    ));
    out.push_str(&format!("Bytes verified: {}\n", report.bytes_verified));
    out.push('\n');
    out.push_str("name\tmethod\tencrypted\tsize\tstatus\terror_code\tmessage\n");
    for e in &report.entries {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            cell(&e.name),
            option_cell(e.method.as_deref()),
            if e.encrypted { "yes" } else { "no" },
            e.size
                .map(|s| s.to_string())
                .unwrap_or_else(|| "-".to_string()),
            e.status.as_str(),
            option_cell(e.error_code.as_deref()),
            option_cell(e.message.as_deref()),
        ));
    }
    if !report.failures.is_empty() {
        out.push_str(&format!("\nFailures ({}):\n", report.failures.len()));
        for f in &report.failures {
            out.push_str(&format!(
                "  {} [{}]: {}\n",
                printable(&f.name),
                f.code,
                printable(&f.message)
            ));
        }
    }
    if report.warnings.is_empty() {
        out.push_str("\nWarnings: none\n");
    } else {
        out.push_str(&format!("\nWarnings ({}):\n", report.warnings.len()));
        for w in &report.warnings {
            out.push_str(&format!("  - {}\n", printable(w)));
        }
    }
    out
}

fn printable(value: &str) -> String {
    crate::printable(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tuckvyn_app::{TestEntryResult, TestFailure, TestStatus};
    use tuckvyn_core::{EncodingSummary, NameEncoding, NameEncodingSource};

    fn sample_report() -> TestReport {
        TestReport {
            ok: false,
            entries_tested: 4,
            bytes_verified: 30,
            passed: 1,
            failed: 1,
            skipped: 1,
            unsupported: 1,
            entries: vec![
                TestEntryResult {
                    id: 1,
                    name: "docs/ok.txt".to_string(),
                    method: Some("Deflate".to_string()),
                    encrypted: false,
                    encryption: None,
                    size: Some(30),
                    status: TestStatus::Passed,
                    error_code: None,
                    message: None,
                },
                TestEntryResult {
                    id: 2,
                    name: "docs/bad.txt".to_string(),
                    method: Some("Deflate".to_string()),
                    encrypted: false,
                    encryption: None,
                    size: Some(12),
                    status: TestStatus::Failed,
                    error_code: Some("E_CORRUPT_ARCHIVE".to_string()),
                    message: Some("corrupt archive: crc mismatch".to_string()),
                },
                TestEntryResult {
                    id: 3,
                    name: "docs/".to_string(),
                    method: None,
                    encrypted: false,
                    encryption: None,
                    size: None,
                    status: TestStatus::Skipped,
                    error_code: None,
                    message: Some("not a regular file; nothing to verify".to_string()),
                },
                TestEntryResult {
                    id: 4,
                    name: "docs/secret.bin".to_string(),
                    method: Some("AES-256".to_string()),
                    encrypted: true,
                    encryption: Some("AES256".to_string()),
                    size: Some(64),
                    status: TestStatus::Unsupported,
                    error_code: Some("E_UNSUPPORTED_FEATURE".to_string()),
                    message: Some("unsupported: AES-256 encrypted entry".to_string()),
                },
            ],
            failures: vec![
                TestFailure {
                    name: "docs/bad.txt".to_string(),
                    code: "E_CORRUPT_ARCHIVE".to_string(),
                    message: "corrupt archive: crc mismatch".to_string(),
                },
                TestFailure {
                    name: "<archive>".to_string(),
                    code: "E_IO".to_string(),
                    message: "archive level problem".to_string(),
                },
            ],
            warnings: vec!["one warning".to_string()],
            encoding: None,
        }
    }

    #[test]
    fn json_report_has_per_entry_fields_and_summary() {
        let value = report_json(&sample_report());
        assert_eq!(value["ok"], json!(false));
        assert_eq!(value["entries_tested"], json!(4));
        assert_eq!(value["bytes_verified"], json!(30));
        assert_eq!(value["passed"], json!(1));
        assert_eq!(value["failed"], json!(1));
        assert_eq!(value["skipped"], json!(1));
        assert_eq!(value["unsupported"], json!(1));
        let entries = value["entries"].as_array().expect("entries array");
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0]["name"], json!("docs/ok.txt"));
        assert_eq!(entries[0]["method"], json!("Deflate"));
        assert_eq!(entries[0]["encrypted"], json!(false));
        assert_eq!(entries[0]["size"], json!(30));
        assert_eq!(entries[0]["status"], json!("passed"));
        assert_eq!(entries[0]["error_code"], Value::Null);
        assert_eq!(entries[1]["status"], json!("failed"));
        assert_eq!(entries[1]["error_code"], json!("E_CORRUPT_ARCHIVE"));
        assert_eq!(entries[2]["status"], json!("skipped"));
        assert_eq!(entries[3]["status"], json!("unsupported"));
        assert_eq!(entries[3]["encrypted"], json!(true));
        assert_eq!(entries[3]["encryption"], json!("AES256"));
        assert_eq!(value["failures"].as_array().map(Vec::len), Some(2));
        assert_eq!(value["failures"][0]["code"], json!("E_CORRUPT_ARCHIVE"));
        assert_eq!(value["warnings"], json!(["one warning"]));
        assert_eq!(value["encoding"], Value::Null);
        assert_eq!(value["encoding_source"], Value::Null);
        assert!(value.get("encoding_confidence").is_none());
    }

    #[test]
    fn encoding_is_reported_in_json_and_text_when_present() {
        let mut automatic = sample_report();
        automatic.encoding = Some(EncodingSummary::new(
            NameEncoding::Gbk,
            NameEncodingSource::Auto { confidence: 95 },
        ));
        let value = report_json(&automatic);
        assert_eq!(value["encoding"], json!("GBK"));
        assert_eq!(value["encoding_source"], json!("automatic"));
        assert_eq!(value["encoding_confidence"], json!(95));
        let text = report_text(Path::new("x.zip"), &automatic);
        assert!(text.contains("\nEncoding: GBK (automatic 95%)\n"), "{text}");

        let mut manual = sample_report();
        manual.encoding = Some(EncodingSummary::new(
            NameEncoding::Big5,
            NameEncodingSource::Manual,
        ));
        let value = report_json(&manual);
        assert_eq!(value["encoding"], json!("Big5"));
        assert_eq!(value["encoding_source"], json!("manual"));
        assert!(value.get("encoding_confidence").is_none());
        let text = report_text(Path::new("x.zip"), &manual);
        assert!(text.contains("\nEncoding: Big5 (manual)\n"), "{text}");
    }

    #[test]
    fn text_report_lists_every_entry_and_the_summary() {
        let text = report_text(Path::new("C:\\data\\sample.zip"), &sample_report());
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "Tuckvyn archive test report");
        assert_eq!(lines[1], "Archive: C:\\data\\sample.zip");
        assert_eq!(lines[2], "Result: FAILED");
        assert_eq!(
            lines[3],
            "Entries: 4 tested (1 passed, 1 failed, 1 skipped, 1 unsupported)"
        );
        assert_eq!(lines[4], "Bytes verified: 30");
        let header = lines
            .iter()
            .position(|l| *l == "name\tmethod\tencrypted\tsize\tstatus\terror_code\tmessage")
            .expect("table header");
        assert_eq!(
            lines[header + 1],
            "docs/ok.txt\tDeflate\tno\t30\tpassed\t-\t-"
        );
        assert_eq!(
            lines[header + 2],
            "docs/bad.txt\tDeflate\tno\t12\tfailed\tE_CORRUPT_ARCHIVE\tcorrupt archive: crc mismatch"
        );
        assert_eq!(
            lines[header + 3],
            "docs/\t-\tno\t-\tskipped\t-\tnot a regular file; nothing to verify"
        );
        assert_eq!(
            lines[header + 4],
            "docs/secret.bin\tAES-256\tyes\t64\tunsupported\tE_UNSUPPORTED_FEATURE\tunsupported: AES-256 encrypted entry"
        );
        assert!(text.contains("Failures (2):"), "{text}");
        assert!(
            text.contains("  docs/bad.txt [E_CORRUPT_ARCHIVE]: corrupt archive: crc mismatch"),
            "{text}"
        );
        assert!(text.contains("Warnings (1):\n  - one warning\n"), "{text}");
        assert!(text.ends_with('\n'));
    }

    #[test]
    fn text_report_escapes_control_characters_in_names() {
        let mut report = sample_report();
        report.entries[0].name = "evil\tname\nline".to_string();
        report.failures.clear();
        report.warnings.clear();
        let text = report_text(Path::new("x.zip"), &report);
        assert!(text.contains("evil\\tname\\nline"), "{text}");
        assert!(text.contains("Result: FAILED"), "{text}");
        // The escaped name keeps every entry on a single table line.
        let row = text
            .lines()
            .find(|l| l.starts_with("evil"))
            .expect("escaped row");
        assert_eq!(row.matches('\t').count(), 6, "{row}");
    }

    #[test]
    fn ok_report_says_ok_and_has_no_failure_section() {
        let mut report = sample_report();
        report.ok = true;
        report.failed = 0;
        report.entries.truncate(1);
        report.failures.clear();
        report.warnings.clear();
        let text = report_text(Path::new("x.zip"), &report);
        assert!(text.contains("Result: OK"), "{text}");
        assert!(!text.contains("Failures ("), "{text}");
        assert!(text.contains("Warnings: none"), "{text}");
    }
}
