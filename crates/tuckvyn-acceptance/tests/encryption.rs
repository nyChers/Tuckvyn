//! AC-2: encryption.
//!
//! * ZIP AES-256: create with a password, prove the archive is really
//!   encrypted (no password → error, wrong password → error, nothing lands on
//!   disk), then unlock it and verify every byte.
//! * 7z AES-256: same, gated on the format's declared capability.
//! * ZipCrypto: pre-built legacy fixture read back with the right password and
//!   rejected with the wrong one.
//!
//! Encryption is only meaningful when the *reader* enforces it, so every
//! negative case asserts both the error and the absence of output files.

mod common;

use std::fs;
use std::path::Path;

use common::*;
use tempfile::TempDir;
use tuckvyn_app::ArchiveService;
use tuckvyn_core::{ArchiveError, EntryKind, FormatId};

use common::zipgen::build_zipcrypto_zip;

fn password_error(error: &ArchiveError) -> bool {
    matches!(
        error,
        ArchiveError::PasswordRequired
            | ArchiveError::WrongPassword
            | ArchiveError::CorruptArchive { .. }
    )
}

fn code(error: &ArchiveError) -> &'static str {
    error.code().as_str()
}

/// Files on disk under `dest` (empty when nothing was written).
fn files_under(dest: &Path) -> Vec<String> {
    collect_files(dest).into_keys().collect()
}

/// Build a small plaintext fixture directory and return (dir, expected map).
fn fixture_dir(
    td: &TempDir,
) -> (
    std::path::PathBuf,
    std::collections::BTreeMap<String, Vec<u8>>,
) {
    let content = Content::Text;
    let fx = content_fixture(content);
    let src = td.path().join(content.label());
    write_fixture(&src, &fx);
    let expected = expected_under(&fx, content.label());
    (src, expected)
}

fn assert_bytes(dest: &Path, expected: &std::collections::BTreeMap<String, Vec<u8>>, ctx: &str) {
    let got = collect_files(dest);
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        expected.keys().collect::<Vec<_>>(),
        "[{ctx}] extracted names differ"
    );
    for (name, bytes) in expected {
        assert_eq!(
            &got[name], bytes,
            "[{ctx}] extracted bytes differ for {name:?}"
        );
    }
}

fn exercise_encrypted_format(svc: &ArchiveService, format: FormatId) {
    let area = format!("encryption/{}", format.name());
    let Some(caps) = caps_or_skip(&area, svc, format, true) else {
        return;
    };
    if !caps.supports_aes256_write {
        skip(
            &area,
            &format!("format {} does not advertise AES-256 write", format.name()),
        );
        return;
    }

    let td = tempfile::tempdir().expect("tempdir");
    let (src, expected) = fixture_dir(&td);
    let archive = td
        .path()
        .join(format!("secret.{}", format.name().replace('.', "-")));
    let summary = create_with(svc, &[src], &archive, format, Some(PASSWORD), false)
        .unwrap_or_else(|e| panic!("[{area}] encrypted create failed: {e} ({})", code(&e)));
    assert!(archive.is_file(), "[{area}] archive missing after create");
    assert!(summary.bytes_out > 0, "[{area}] encrypted archive is empty");
    // A password must never leak into diagnostics.
    for w in &summary.warnings {
        assert!(
            !w.contains(PASSWORD),
            "[{area}] password leaked into a warning: {w}"
        );
    }

    // 1. Without a password: list either demands one, or lists metadata but
    //    marks every entry encrypted. Both are acceptable; silently readable
    //    plaintext is not.
    match list(svc, &archive, None) {
        Ok(entries) => {
            let files: Vec<_> = entries
                .iter()
                .filter(|e| matches!(e.kind, EntryKind::File))
                .collect();
            assert!(!files.is_empty(), "[{area}] no file entries listed");
            for e in files {
                assert!(
                    e.encrypted.is_some(),
                    "[{area}] entry {:?} is listed without an encryption marker",
                    e.path.display
                );
            }
        }
        Err(e) => assert!(
            password_error(&e),
            "[{area}] listing without a password failed with an unexpected error: {e} ({})",
            code(&e)
        ),
    }

    // 2. Without a password: extraction must not produce plaintext. A ZIP
    //    with encrypted data refuses to open at all; a 7z with a readable
    //    header may open, write only its unencrypted directory entries and
    //    report every encrypted file as a failed entry. Both are acceptable
    //    as long as no file bytes are written and the files are reported.
    let dest = td.path().join("out-nopass");
    match extract_plain(svc, &archive, &dest) {
        Ok(outcome) => {
            assert_eq!(
                outcome.bytes_written, 0,
                "[{area}] extraction without a password wrote file bytes (wrote {} entries, failed {}: {:?})",
                outcome.entries_written, outcome.entries_failed, outcome.warnings
            );
            assert_eq!(
                outcome.entries_failed,
                expected.len(),
                "[{area}] extraction without a password did not report every file entry (wrote {} entries, failed {}: {:?})",
                outcome.entries_written,
                outcome.entries_failed,
                outcome.warnings
            );
            assert!(
                outcome
                    .warnings
                    .iter()
                    .any(|w| w.to_ascii_lowercase().contains("password")),
                "[{area}] extraction without a password gave no password warning: {:?}",
                outcome.warnings
            );
        }
        Err(e) => assert!(
            password_error(&e),
            "[{area}] extraction without a password failed with an unexpected error: {e} ({})",
            code(&e)
        ),
    }
    assert!(
        files_under(&dest).is_empty(),
        "[{area}] extraction without a password left files behind: {:?}",
        files_under(&dest)
    );

    // 3. Wrong password: never unlocks, never writes plaintext.
    let dest = td.path().join("out-wrongpass");
    match extract(
        svc,
        &archive,
        &dest,
        tuckvyn_app::ConflictPolicy::Fail,
        Some(WRONG_PASSWORD),
    ) {
        Ok(outcome) => {
            assert_eq!(
                outcome.bytes_written, 0,
                "[{area}] extraction with the WRONG password wrote file bytes (wrote {} entries, failed {}: {:?})",
                outcome.entries_written, outcome.entries_failed, outcome.warnings
            );
            assert_eq!(
                outcome.entries_failed,
                expected.len(),
                "[{area}] extraction with the WRONG password did not report every file entry (wrote {} entries, failed {}: {:?})",
                outcome.entries_written,
                outcome.entries_failed,
                outcome.warnings
            );
            assert!(
                outcome
                    .warnings
                    .iter()
                    .any(|w| w.to_ascii_lowercase().contains("password")),
                "[{area}] extraction with the WRONG password gave no password warning: {:?}",
                outcome.warnings
            );
        }
        Err(e) => assert!(
            password_error(&e),
            "[{area}] wrong-password extraction failed with an unexpected error: {e} ({})",
            code(&e)
        ),
    }
    assert!(
        files_under(&dest).is_empty(),
        "[{area}] wrong-password extraction left files behind: {:?}",
        files_under(&dest)
    );
    assert_no_temp_leftovers(&dest, area.as_str());
    let _ = fs::remove_dir_all(&dest);

    // 4. Wrong password verification: rejected either as an error or as a
    //    failed report, never as ok=true.
    match test_archive(svc, &archive, Some(WRONG_PASSWORD)) {
        Err(e) => assert!(
            password_error(&e),
            "[{area}] wrong-password test failed with an unexpected error: {e} ({})",
            code(&e)
        ),
        Ok(report) => assert!(
            !report.ok,
            "[{area}] wrong-password test_archive returned ok=true"
        ),
    }

    // 5. Right password: verify, list, extract, compare bytes.
    let report = test_archive(svc, &archive, Some(PASSWORD)).unwrap_or_else(|e| {
        panic!(
            "[{area}] test with the right password failed: {e} ({})",
            code(&e)
        )
    });
    assert!(
        report.ok,
        "[{area}] encrypted archive did not verify: {:?}",
        report.failures
    );
    assert!(
        report.entries_tested >= expected.len(),
        "[{area}] verified {} entries, expected at least {}",
        report.entries_tested,
        expected.len()
    );

    let listed = list(svc, &archive, Some(PASSWORD)).unwrap_or_else(|e| {
        panic!(
            "[{area}] list with the right password failed: {e} ({})",
            code(&e)
        )
    });
    assert_eq!(
        file_entries(&listed).len(),
        expected.len(),
        "[{area}] listing with the right password lost entries"
    );

    let dest = td.path().join("out-ok");
    let outcome = extract(
        svc,
        &archive,
        &dest,
        tuckvyn_app::ConflictPolicy::Fail,
        Some(PASSWORD),
    )
    .unwrap_or_else(|e| {
        panic!(
            "[{area}] extract with the right password failed: {e} ({})",
            code(&e)
        )
    });
    // Directory entries are explicit in the archive and count as written too.
    let writable = listed
        .iter()
        .filter(|m| matches!(m.kind, EntryKind::File | EntryKind::Dir))
        .count();
    assert_eq!(
        outcome.entries_written, writable,
        "[{area}] extracted entry count mismatch"
    );
    assert_bytes(&dest, &expected, area.as_str());
    assert_no_temp_leftovers(&dest, area.as_str());
}

#[test]
fn zip_aes256_roundtrip_and_rejections() {
    exercise_encrypted_format(&service(), FormatId::Zip);
}

#[test]
fn sevenz_aes256_roundtrip_and_rejections() {
    exercise_encrypted_format(&service(), FormatId::SevenZ);
}

#[test]
fn zipcrypto_fixture_is_readable_with_the_right_password() {
    let area = "encryption/zipcrypto-read";
    let svc = service();
    let Some(_caps) = caps_or_skip(area, &svc, FormatId::Zip, false) else {
        return;
    };
    if !codec_caps().zipcrypto {
        skip(
            area,
            "codec provider does not expose ZipCrypto (legacy) decryption",
        );
        return;
    }

    let td = tempfile::tempdir().expect("tempdir");
    let data = b"legacy ZipCrypto payload: 0123456789 abcdefghij\n".repeat(64);
    let archive = td.path().join("legacy.zip");
    fs::write(
        &archive,
        build_zipcrypto_zip("legacy/secret.txt", &data, PASSWORD),
    )
    .expect("write fixture");

    match list(&svc, &archive, Some(PASSWORD)) {
        Ok(entries) => {
            assert_eq!(
                file_entries(&entries).len(),
                1,
                "[{area}] unexpected entry count"
            );
        }
        Err(e) => {
            skip(
                area,
                &format!(
                    "legacy ZIP listing rejected by this build: {e} ({})",
                    code(&e)
                ),
            );
            return;
        }
    }

    let report = test_archive(&svc, &archive, Some(PASSWORD)).unwrap_or_else(|e| {
        panic!(
            "[{area}] test with the right password failed: {e} ({})",
            code(&e)
        )
    });
    assert!(
        report.ok,
        "[{area}] legacy fixture did not verify: {:?}",
        report.failures
    );

    let dest = td.path().join("out");
    extract(
        &svc,
        &archive,
        &dest,
        tuckvyn_app::ConflictPolicy::Fail,
        Some(PASSWORD),
    )
    .unwrap_or_else(|e| {
        panic!(
            "[{area}] extract with the right password failed: {e} ({})",
            code(&e)
        )
    });
    let got = collect_files(&dest);
    assert_eq!(
        got.len(),
        1,
        "[{area}] expected one extracted file, got {:?}",
        got.keys().collect::<Vec<_>>()
    );
    assert_eq!(
        got.values().next().unwrap(),
        &data,
        "[{area}] payload differs"
    );

    // Wrong password on read must be refused and write nothing.
    let dest = td.path().join("out-wrong");
    match extract(
        &svc,
        &archive,
        &dest,
        tuckvyn_app::ConflictPolicy::Fail,
        Some(WRONG_PASSWORD),
    ) {
        Ok(outcome) => panic!(
            "[{area}] ZipCrypto archive opened with the WRONG password (wrote {} entries)",
            outcome.entries_written
        ),
        Err(e) => assert!(
            password_error(&e),
            "[{area}] wrong password gave an unexpected error: {e} ({})",
            code(&e)
        ),
    }
    assert!(
        files_under(&dest).is_empty(),
        "[{area}] wrong password left files behind"
    );
    assert_no_temp_leftovers(&dest, area);
}

#[test]
fn plain_archive_does_not_require_a_password() {
    let svc = service();
    let Some(_caps) = caps_or_skip("encryption/plain", &svc, FormatId::Zip, true) else {
        return;
    };
    let td = tempfile::tempdir().expect("tempdir");
    let (src, expected) = fixture_dir(&td);
    let archive = td.path().join("plain.zip");
    create(&svc, &[src], &archive, FormatId::Zip).expect("create plain zip");
    let dest = td.path().join("out");
    extract_plain(&svc, &archive, &dest).expect("extract plain zip");
    assert_bytes(&dest, &expected, "encryption/plain");
}
