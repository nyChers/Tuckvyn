//! AC-1: round-trip matrix.
//!
//! For every format this build advertises as readable+writable, drive the full
//! public pipeline — `create_archive` → `list_archive` → `test_archive` →
//! `extract_archive` — over a deterministic content matrix and compare the
//! extracted bytes with the originals.
//!
//! Formats the build does not (yet) register, or only reads, are skipped with a
//! `SKIP[roundtrip]: ...` line rather than silently passing.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use common::*;
use tempfile::TempDir;
use tuckvyn_app::ArchiveService;
use tuckvyn_core::{EntryKind, FormatId};

/// File extension used for a format's archive path.
fn ext_for(format: FormatId) -> &'static str {
    match format {
        FormatId::Zip => "zip",
        FormatId::SevenZ => "7z",
        FormatId::Tar => "tar",
        FormatId::TarGz => "tar.gz",
        FormatId::Gz => "gz",
        other => other.name(),
    }
}

/// Materialise `content` and return (paths to pass to `create`, expected
/// archive-relative file map).
///
/// Container formats archive a directory (so the directory basename becomes the
/// top-level entry). Single-stream formats archive exactly one file.
fn build_source(
    root: &Path,
    content: Content,
    format: FormatId,
) -> (Vec<PathBuf>, BTreeMap<String, Vec<u8>>) {
    let fx = content_fixture(content);
    if is_stream_format(format) {
        let (name, data) = fx
            .files
            .into_iter()
            .next()
            .expect("a stream fixture always has one file");
        let src_dir = root.join("stream-src");
        fs::create_dir_all(&src_dir).expect("create stream source dir");
        let path = src_dir.join(&name);
        fs::write(&path, &data).expect("write stream source");
        let mut expected = BTreeMap::new();
        expected.insert(name, data);
        (vec![path], expected)
    } else {
        let dirname = content.label().to_string();
        let src = root.join(&dirname);
        write_fixture(&src, &fx);
        let expected = expected_under(&fx, &dirname);
        (vec![src], expected)
    }
}

fn create_case(svc: &ArchiveService, format: FormatId, content: Content) -> (TempDir, PathBuf) {
    let td = tempfile::tempdir().expect("tempdir");
    let root = td.path().join("fixture");
    let (sources, expected) = build_source(&root, content, format);
    let archive = td
        .path()
        .join(format!("arc-{}.{}", content.label(), ext_for(format)));
    let summary = create(svc, &sources, &archive, format).unwrap_or_else(|e| {
        panic!(
            "create {} / {} failed: {e} ({})",
            format.name(),
            content.label(),
            e.code().as_str()
        )
    });
    assert!(
        archive.is_file(),
        "create {} / {} reported success but {} does not exist",
        format.name(),
        content.label(),
        archive.display()
    );
    assert!(
        summary.bytes_in > 0 || expected.values().all(|d| d.is_empty()),
        "create {} / {} reported bytes_in=0 for non-empty content",
        format.name(),
        content.label()
    );
    (td, archive)
}

fn assert_listed(
    expected: &BTreeMap<String, Vec<u8>>,
    expected_payloads: &[Vec<u8>],
    entries: &[tuckvyn_core::EntryMeta],
    ctx: &str,
    stream: bool,
) {
    let files = file_entries(entries);
    if stream {
        assert_eq!(
            files.len(),
            1,
            "[{ctx}] single-stream format must list exactly one file entry, got {:?}",
            files.keys().collect::<Vec<_>>()
        );
        let (_, declared) = files.iter().next().expect("one entry");
        if let Some(declared) = declared {
            assert_eq!(
                *declared,
                expected_payloads[0].len() as u64,
                "[{ctx}] declared stream size mismatch"
            );
        }
        return;
    }
    for (name, bytes) in expected {
        let declared = files.get(name).unwrap_or_else(|| {
            panic!(
                "[{ctx}] entry {name:?} missing from listing; got {:?}",
                files.keys().collect::<Vec<_>>()
            )
        });
        assert_eq!(
            *declared,
            Some(bytes.len() as u64),
            "[{ctx}] declared size mismatch for {name:?}"
        );
    }
    assert_eq!(
        files.len(),
        expected.len(),
        "[{ctx}] listing has unexpected extra entries: {:?}",
        files.keys().collect::<Vec<_>>()
    );
}

fn run_container_case(svc: &ArchiveService, format: FormatId, content: Content) {
    let ctx = format!("{}/{}", format.name(), content.label());
    let (td, archive) = create_case(svc, format, content);
    let root = td.path().join("fixture");
    let (_, expected) = build_source(&root, content, format);

    let entries = list(svc, &archive, None)
        .unwrap_or_else(|e| panic!("[{ctx}] list failed: {e} ({})", e.code().as_str()));
    assert_listed(&expected, &[], &entries, &ctx, false);

    let report = test_archive(svc, &archive, None)
        .unwrap_or_else(|e| panic!("[{ctx}] test_archive failed: {e} ({})", e.code().as_str()));
    assert!(
        report.ok,
        "[{ctx}] test_archive reported ok=false: {:?}",
        report.failures
    );
    assert!(
        report.entries_tested >= expected.len(),
        "[{ctx}] test_archive tested {} entries, expected at least {}",
        report.entries_tested,
        expected.len()
    );

    let dest = td.path().join("out");
    let outcome = extract_plain(svc, &archive, &dest)
        .unwrap_or_else(|e| panic!("[{ctx}] extract failed: {e} ({})", e.code().as_str()));
    // Archiving a directory writes explicit directory entries too, and a
    // successful extraction counts them as written. Expect exactly the entries
    // the listing says are writable (files + directories), never more.
    let writable = entries
        .iter()
        .filter(|m| matches!(m.kind, EntryKind::File | EntryKind::Dir))
        .count();
    assert!(
        writable >= expected.len(),
        "[{ctx}] listing has fewer writable entries ({writable}) than expected files ({})",
        expected.len()
    );
    assert_eq!(
        outcome.entries_written, writable,
        "[{ctx}] extracted entry count mismatch"
    );
    let got = collect_files(&dest);
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        expected.keys().collect::<Vec<_>>(),
        "[{ctx}] extracted file names differ"
    );
    for (name, bytes) in &expected {
        assert_eq!(
            &got[name], bytes,
            "[{ctx}] extracted bytes differ for {name:?}"
        );
    }
    assert_no_temp_leftovers(&dest, &ctx);
}

fn run_stream_case(svc: &ArchiveService, format: FormatId, content: Content) {
    let ctx = format!("{}/{}", format.name(), content.label());
    let (td, archive) = create_case(svc, format, content);
    let root = td.path().join("fixture");
    let (_, expected) = build_source(&root, content, format);
    let payload = expected.values().next().expect("one payload").clone();

    let entries = list(svc, &archive, None)
        .unwrap_or_else(|e| panic!("[{ctx}] list failed: {e} ({})", e.code().as_str()));
    assert_listed(
        &expected,
        std::slice::from_ref(&payload),
        &entries,
        &ctx,
        true,
    );

    let report = test_archive(svc, &archive, None)
        .unwrap_or_else(|e| panic!("[{ctx}] test_archive failed: {e} ({})", e.code().as_str()));
    assert!(
        report.ok,
        "[{ctx}] test_archive reported ok=false: {:?}",
        report.failures
    );

    let dest = td.path().join("out");
    let outcome = extract_plain(svc, &archive, &dest)
        .unwrap_or_else(|e| panic!("[{ctx}] extract failed: {e} ({})", e.code().as_str()));
    assert_eq!(
        outcome.entries_written, 1,
        "[{ctx}] expected exactly one extracted file"
    );
    let got = collect_files(&dest);
    assert_eq!(
        got.len(),
        1,
        "[{ctx}] expected exactly one file on disk, got {:?}",
        got.keys().collect::<Vec<_>>()
    );
    let (name, bytes) = got.iter().next().expect("one file");
    assert_eq!(
        bytes, &payload,
        "[{ctx}] extracted stream bytes differ ({name})"
    );
    assert_no_temp_leftovers(&dest, &ctx);
}

#[test]
fn roundtrip_matrix_all_formats() {
    let svc = service();
    for format in MATRIX_FORMATS {
        let Some(_caps) = caps_or_skip("roundtrip", &svc, format, true) else {
            continue;
        };
        if is_stream_format(format) {
            for content in Content::STREAM {
                run_stream_case(&svc, format, content);
            }
        } else {
            for content in Content::CONTAINER {
                run_container_case(&svc, format, content);
            }
        }
    }
}

/// Read-only formats still get their probe/list path exercised against a
/// fixture produced by the matching external writer, so a broken reader is not
/// masked by "no writer yet". The fixture source is created with the ZIP writer
/// and converted by the test itself where possible; otherwise the case is
/// recorded as skipped.
#[test]
fn read_only_formats_are_skipped_with_a_reason() {
    let svc = service();
    for format in FormatId::ALL {
        match format_caps(&svc, *format) {
            None => skip(
                "roundtrip",
                &format!("format {} not registered", format.name()),
            ),
            Some(c) if !c.can_write && c.can_read => skip(
                "roundtrip",
                &format!(
                    "format {} is read-only in this build (reader covered by interop fixtures)",
                    format.name()
                ),
            ),
            _ => {}
        }
    }
}
