//! AC-7 / AC-9: corruption, truncation and cancellation.
//!
//! * A single damaged entry is *reported*, not silently extracted: `test`
//!   returns `ok = false` with the damaged entry named, and extraction fails
//!   that entry while still writing the healthy ones.
//! * Truncated, empty or garbage input yields an explicit, stable error code —
//!   never a panic, never partial files left behind.
//! * A pre-cancelled token yields `E_CANCELLED` and writes nothing.

mod common;

use std::fs;
use std::path::Path;

use common::zipgen::{Entry, build_zip, build_zip_with_offsets, crc32};
use common::*;
use tempfile::TempDir;
use tuckvyn_app::{ArchiveService, CancelToken, ConflictPolicy, ExtractRequest};
use tuckvyn_core::{ArchiveError, FormatId};

fn zip_or_skip(svc: &ArchiveService, area: &str) -> bool {
    caps_or_skip(area, svc, FormatId::Zip, true).is_some()
}

fn explicit_error(error: &ArchiveError) -> bool {
    matches!(
        error.code().as_str(),
        "E_CORRUPT_ARCHIVE"
            | "E_UNSUPPORTED"
            | "E_UNSUPPORTED_FORMAT"
            | "E_IO"
            | "E_SECURITY_ARCHIVE"
            | "E_LIMIT_EXCEEDED"
    )
}

/// Extract and require an explicit error with nothing left on disk.
fn expect_fatal(svc: &ArchiveService, td: &TempDir, archive: &Path, ctx: &str) {
    let dest = td.path().join("dest");
    let _ = fs::remove_dir_all(&dest);
    fs::create_dir_all(&dest).expect("create dest");

    let listed = list(svc, archive, None);
    if let Ok(entries) = &listed {
        let _ = entries;
    }
    let tested = test_archive(svc, archive, None);
    match tested {
        Ok(report) => {
            // A damaged container may still list as a report with ok=false.
            assert!(
                !report.ok,
                "[{ctx}] damaged archive reported ok=true by test_archive"
            );
        }
        Err(e) => assert!(
            explicit_error(&e),
            "[{ctx}] test_archive gave a non-explicit error: {e} ({})",
            e.code().as_str()
        ),
    }

    match extract(svc, archive, &dest, ConflictPolicy::Fail, None) {
        Ok(outcome) => {
            assert_eq!(
                outcome.entries_written, 0,
                "[{ctx}] damaged archive wrote {} entries",
                outcome.entries_written
            );
            assert!(
                collect_files(&dest).is_empty(),
                "[{ctx}] damaged archive left files: {:?}",
                collect_files(&dest).keys().collect::<Vec<_>>()
            );
        }
        Err(e) => assert!(
            explicit_error(&e),
            "[{ctx}] extract gave a non-explicit error: {e} ({})",
            e.code().as_str()
        ),
    }
    assert!(
        collect_files(&dest).is_empty(),
        "[{ctx}] files left behind after failure"
    );
    assert_no_temp_leftovers(&dest, ctx);
}

#[test]
fn damaged_entry_is_reported_by_test_and_not_extracted() {
    let svc = service();
    let area = "corruption/crc-mismatch";
    if !zip_or_skip(&svc, area) {
        return;
    }
    let good_before = b"healthy entry before the damage\n".to_vec();
    let bad_plain = b"this payload will be damaged after the archive is built\n".repeat(8);
    let good_after = b"healthy entry after the damage\n".to_vec();

    let entries = vec![
        Entry::stored("good-before.txt", good_before.clone()),
        Entry::stored("bad.txt", bad_plain.clone()).with_crc(crc32(&bad_plain) ^ 0xDEAD_BEEF),
        Entry::stored("good-after.txt", good_after.clone()),
    ];
    let (mut bytes, offsets) = build_zip_with_offsets(&entries);
    // Flip one payload byte of the middle entry (and its CRC is wrong too).
    bytes[offsets[1].data + 3] ^= 0x5A;

    let td = tempfile::tempdir().expect("tempdir");
    let archive = td.path().join("damaged.zip");
    fs::write(&archive, &bytes).expect("write archive");

    // The container is intact, so listing should still work (metadata only).
    match list(&svc, &archive, None) {
        Ok(entries) => {
            let names = entry_names(&entries);
            assert!(
                names.iter().any(|n| n == "bad.txt"),
                "[{area}] bad.txt missing from listing: {names:?}"
            );
        }
        Err(e) => assert!(
            explicit_error(&e),
            "[{area}] listing an intact container failed oddly: {e} ({})",
            e.code().as_str()
        ),
    }

    // test must notice the damage and name the entry.
    let report = test_archive(&svc, &archive, None).unwrap_or_else(|e| {
        panic!(
            "[{area}] test_archive returned a fatal error for a damaged entry: {e} ({})",
            e.code().as_str()
        )
    });
    assert!(
        !report.ok,
        "[{area}] test_archive reported ok=true for a damaged entry"
    );
    assert!(
        report.failures.iter().any(|f| f.name.contains("bad.txt")),
        "[{area}] failures do not name bad.txt: {:?}",
        report.failures
    );
    assert!(
        !report.failures.iter().any(|f| f.name.contains("good-")),
        "[{area}] healthy entries were reported as failures: {:?}",
        report.failures
    );

    // Extraction: bad.txt must not appear with garbage; the good entries must.
    let dest = td.path().join("dest");
    fs::create_dir_all(&dest).expect("create dest");
    match extract(&svc, &archive, &dest, ConflictPolicy::Fail, None) {
        Ok(outcome) => {
            let files = collect_files(&dest);
            assert_eq!(
                files.get("good-before.txt").map(|v| v.as_slice()),
                Some(good_before.as_slice()),
                "[{area}] good-before.txt missing or wrong"
            );
            assert_eq!(
                files.get("good-after.txt").map(|v| v.as_slice()),
                Some(good_after.as_slice()),
                "[{area}] good-after.txt missing or wrong (damage aborted the archive)"
            );
            assert!(
                !files.contains_key("bad.txt"),
                "[{area}] the damaged entry was written to disk ({} bytes)",
                files.get("bad.txt").map(|v| v.len()).unwrap_or(0)
            );
            assert!(
                !outcome.warnings.is_empty(),
                "[{area}] damaged entry was skipped without any warning"
            );
        }
        Err(e) => assert!(
            explicit_error(&e),
            "[{area}] extraction failed with a non-explicit error: {e} ({})",
            e.code().as_str()
        ),
    }
    assert_no_temp_leftovers(&dest, area);
}

#[test]
fn truncated_zip_is_rejected_explicitly() {
    let svc = service();
    let area = "corruption/truncated";
    if !zip_or_skip(&svc, area) {
        return;
    }
    let clean = build_zip(&[
        Entry::stored("a.txt", &b"alpha\n"[..]),
        Entry::stored("b.txt", &b"beta\n"[..]),
    ]);

    // Full archive cut at several fractions, plus cuts right before/inside the
    // end-of-central-directory record.
    let cuts = [
        ("head", 8usize),
        ("quarter", clean.len() / 4),
        ("half", clean.len() / 2),
        ("three-quarters", clean.len() * 3 / 4),
        ("missing-eocd", clean.len().saturating_sub(22)),
        ("minus-one-byte", clean.len() - 1),
        ("empty", 0usize),
    ];
    for (label, cut) in cuts {
        let td = tempfile::tempdir().expect("tempdir");
        let archive = td.path().join("truncated.zip");
        fs::write(&archive, &clean[..cut.min(clean.len())]).expect("write truncated");
        expect_fatal(&svc, &td, &archive, &format!("{area}/{label}"));
    }
}

#[test]
fn garbage_and_non_zip_input_is_rejected_explicitly() {
    let svc = service();
    let area = "corruption/garbage";
    if !zip_or_skip(&svc, area) {
        return;
    }
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("random-bytes", pseudo_random(4096, 0xBAD5EED)),
        ("plain-text", b"this is not an archive at all\n".to_vec()),
        ("zero-bytes", vec![0u8; 1024]),
        ("fake-pk-header", {
            let mut v = b"PK\x03\x04".to_vec();
            v.extend_from_slice(&pseudo_random(200, 7));
            v
        }),
    ];
    for (label, bytes) in cases {
        let td = tempfile::tempdir().expect("tempdir");
        let archive = td.path().join("garbage.zip");
        fs::write(&archive, &bytes).expect("write garbage");
        expect_fatal(&svc, &td, &archive, &format!("{area}/{label}"));
    }
}

#[test]
fn truncated_tar_gz_is_rejected_or_reported() {
    // A gzip stream cut in half must not panic; it either fails explicitly or
    // verifies as not-ok after the truncation is noticed.
    let svc = service();
    let area = "corruption/truncated-tar-gz";
    let Some(_caps) = caps_or_skip(area, &svc, FormatId::TarGz, true) else {
        return;
    };
    let td = tempfile::tempdir().expect("tempdir");
    let src = td.path().join("src");
    fs::create_dir_all(&src).expect("create src");
    fs::write(src.join("file.txt"), text_payload()).expect("write");
    let archive = td.path().join("a.tar.gz");
    create(&svc, &[src], &archive, FormatId::TarGz).expect("create tar.gz");
    let bytes = fs::read(&archive).expect("read");
    let cut = bytes.len() * 2 / 3;
    let broken = td.path().join("broken.tar.gz");
    fs::write(&broken, &bytes[..cut]).expect("write broken");

    let dest = td.path().join("dest");
    fs::create_dir_all(&dest).expect("create dest");
    match extract(&svc, &broken, &dest, ConflictPolicy::Fail, None) {
        Ok(_) => {
            // A partial stream may yield a partial file; that is only
            // acceptable if the tool reported it. Require a report of trouble.
            let report = test_archive(&svc, &broken, None);
            let flagged = match report {
                Ok(r) => !r.ok || !r.warnings.is_empty(),
                Err(_) => true,
            };
            assert!(
                flagged,
                "[{area}] truncated tar.gz extracted silently with no error and no warning"
            );
        }
        Err(e) => assert!(
            explicit_error(&e),
            "[{area}] unexpected error code for truncated tar.gz: {e} ({})",
            e.code().as_str()
        ),
    }
    assert_no_temp_leftovers(&dest, area);
}

#[test]
fn pre_cancelled_extract_writes_nothing() {
    let svc = service();
    let area = "cancellation/extract";
    if !zip_or_skip(&svc, area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let src = td.path().join("src");
    fs::create_dir_all(&src).expect("create src");
    fs::write(src.join("a.txt"), text_payload()).expect("write");
    let archive = td.path().join("cancel.zip");
    create(&svc, &[src], &archive, FormatId::Zip).expect("create");

    let dest = td.path().join("dest");
    let token = CancelToken::new();
    token.cancel();
    let request = ExtractRequest::all(&archive, &dest);
    let mut progress = |_p: &tuckvyn_app::Progress| {};
    let result = svc.extract_archive(&request, &token, &mut progress);
    match result {
        Err(ArchiveError::Cancelled) => {}
        Err(e) => panic!(
            "[{area}] cancelled extract returned an unexpected error: {e} ({})",
            e.code().as_str()
        ),
        Ok(outcome) => assert_eq!(
            outcome.entries_written, 0,
            "[{area}] cancelled extract wrote entries"
        ),
    }
    assert!(
        collect_files(&dest).is_empty(),
        "[{area}] cancelled extract left files: {:?}",
        collect_files(&dest).keys().collect::<Vec<_>>()
    );
    assert_no_temp_leftovers(&dest, area);
}

#[test]
fn destination_that_is_a_file_is_refused() {
    let svc = service();
    let area = "corruption/dest-is-file";
    if !zip_or_skip(&svc, area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let archive = td.path().join("ok.zip");
    fs::write(
        &archive,
        build_zip(&[Entry::stored("a.txt", &b"alpha\n"[..])]),
    )
    .expect("write zip");
    let dest = td.path().join("dest");
    fs::write(&dest, b"i am a file, not a directory\n").expect("write dest file");
    match extract(&svc, &archive, &dest, ConflictPolicy::Fail, None) {
        Ok(outcome) => panic!(
            "[{area}] extraction into a regular file succeeded (wrote {} entries)",
            outcome.entries_written
        ),
        Err(e) => assert!(
            matches!(
                e.code().as_str(),
                "E_IO" | "E_CONFLICT" | "E_PERMISSION_DENIED"
            ),
            "[{area}] unexpected error: {e} ({})",
            e.code().as_str()
        ),
    }
    assert_eq!(
        fs::read(&dest).expect("read dest"),
        b"i am a file, not a directory\n",
        "[{area}] the pre-existing file was modified"
    );
    assert_no_temp_leftovers(&dest, area);
}
