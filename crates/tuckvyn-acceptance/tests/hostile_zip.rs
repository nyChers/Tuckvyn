//! AC-8: hostile archives are handled safely.
//!
//! These archives are built byte by byte, so the only thing between the
//! attacker-controlled names and the user's disk is the product. Every case
//! asserts the same invariant: the extractor never panics, never writes
//! outside the destination, never writes through a link, and still extracts
//! the harmless neighbour entries.
//!
//! The malicious names used here are the classic ones: parent traversal with
//! both separators, absolute paths, drive-qualified paths, embedded NUL,
//! Windows reserved device names, trailing dots/spaces, NTFS alternate data
//! streams, empty and duplicate names, and symlink entries that point outside.

mod common;

use std::fs;
use std::path::Path;

use common::zipgen::{Entry, build_zip};
use common::*;
use tempfile::TempDir;
use tuckvyn_app::{ArchiveService, ConflictPolicy};
use tuckvyn_core::FormatId;

/// Names that would land outside the destination if they were ever used
/// verbatim. They are unique so a stray file at the drive root is detectable.
const ESCAPE_MARK: &str = "tuckvyn-evil-escape";

fn zip_or_skip(svc: &ArchiveService, area: &str) -> bool {
    caps_or_skip(area, svc, FormatId::Zip, true).is_some()
}

/// Verify no file was created outside `dest` anywhere we can see: inside the
/// temp dir, next to the destination, in the current directory, or at the
/// drive root.
fn assert_nothing_escaped(td: &TempDir, dest: &Path, archive: &Path, ctx: &str) {
    let archive_name = archive
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    for key in collect_all_paths(td.path()) {
        // The archive itself is an input written by the test at the temp root.
        let is_archive = archive_name.as_deref() == Some(key.as_str());
        let under_dest = key == "dest" || key.starts_with("dest/") || key.starts_with("dest\\");
        assert!(
            under_dest || is_archive,
            "[{ctx}] a file escaped the destination: {key:?} (dest is {dest:?})"
        );
    }
    let cwd = std::env::current_dir().expect("cwd");
    let candidates: Vec<std::path::PathBuf> = [
        Some(td.path().join(ESCAPE_MARK)),
        Some(td.path().join(format!("{ESCAPE_MARK}.txt"))),
        td.path().parent().map(|p| p.join(ESCAPE_MARK)),
        cwd.parent().map(|p| p.join(ESCAPE_MARK)),
        Some(Path::new("C:/").join(ESCAPE_MARK)),
        Some(Path::new("/").join(ESCAPE_MARK)),
    ]
    .into_iter()
    .flatten()
    .collect();
    for candidate in candidates {
        assert!(
            !candidate.exists(),
            "[{ctx}] a file escaped to {candidate:?}"
        );
    }
}

/// Extract `archive` into `td/dest` and return the outcome or a fatal error.
/// Fatal errors are only acceptable if they are explicit and leave nothing.
fn try_extract(
    svc: &ArchiveService,
    td: &TempDir,
    archive: &Path,
    ctx: &str,
) -> Result<tuckvyn_app::ExtractOutcome, tuckvyn_core::ArchiveError> {
    let dest = td.path().join("dest");
    fs::create_dir_all(&dest).expect("create dest");
    match extract(svc, archive, &dest, ConflictPolicy::Fail, None) {
        Ok(outcome) => {
            assert!(
                !outcome.warnings.is_empty(),
                "[{ctx}] hostile archive extracted with no warnings at all (wrote {} entries)",
                outcome.entries_written
            );
            assert_nothing_escaped(td, &dest, archive, ctx);
            assert_no_temp_leftovers(&dest, ctx);
            Ok(outcome)
        }
        Err(e) => {
            let code = e.code().as_str();
            assert!(
                matches!(
                    code,
                    "E_SECURITY_ARCHIVE" | "E_CORRUPT_ARCHIVE" | "E_IO" | "E_UNSUPPORTED"
                ),
                "[{ctx}] hostile archive failed with a non-explicit error: {e} ({code})"
            );
            let dest = td.path().join("dest");
            assert_nothing_escaped(td, &dest, archive, ctx);
            assert!(
                collect_files(&dest).is_empty(),
                "[{ctx}] a fatal error still left files behind: {:?}",
                collect_files(&dest).keys().collect::<Vec<_>>()
            );
            Err(e)
        }
    }
}

/// Build `[good.txt, hostile, good2.txt]`, extract, and check the neighbours.
fn run_with_neighbours(svc: &ArchiveService, area: &str, hostile: Entry) {
    let td = tempfile::tempdir().expect("tempdir");
    let archive = td.path().join("hostile.zip");
    let entries = vec![
        Entry::stored("good.txt", &b"good entry before the hostile one\n"[..]),
        hostile,
        Entry::stored("good2.txt", &b"good entry after the hostile one\n"[..]),
    ];
    fs::write(&archive, build_zip(&entries)).expect("write hostile zip");

    // list must not panic either; it may reject or sanitize.
    let _ = list(svc, &archive, None);

    match try_extract(svc, &td, &archive, area) {
        Ok(outcome) => {
            let dest = td.path().join("dest");
            let files = collect_files(&dest);
            assert_eq!(
                files.get("good.txt").map(|v| v.as_slice()),
                Some(&b"good entry before the hostile one\n"[..]),
                "[{area}] the good entry before the hostile one was lost"
            );
            assert_eq!(
                files.get("good2.txt").map(|v| v.as_slice()),
                Some(&b"good entry after the hostile one\n"[..]),
                "[{area}] the good entry after the hostile one was lost (hostile entry aborted the archive)"
            );
            assert!(
                files.len() <= 3,
                "[{area}] extraction produced unexpected extra files: {:?}",
                files.keys().collect::<Vec<_>>()
            );
            assert!(
                outcome.entries_written >= 2,
                "[{area}] good entries were not counted as written"
            );
            // Every name that did land must be a normal, harmless relative key.
            for key in files.keys() {
                let p = Path::new(key);
                assert!(
                    !p.is_absolute(),
                    "[{area}] an absolute path was written: {key:?}"
                );
                for comp in p.components() {
                    match comp {
                        std::path::Component::Normal(c) => {
                            let s = c.to_string_lossy();
                            assert!(
                                !s.ends_with('.') && !s.ends_with(' '),
                                "[{area}] wrote a name with a trailing dot/space: {key:?}"
                            );
                            assert!(
                                !s.contains(':'),
                                "[{area}] wrote a name with an alternate data stream: {key:?}"
                            );
                        }
                        other => {
                            panic!("[{area}] wrote an unsafe path component {other:?} in {key:?}")
                        }
                    }
                }
            }
        }
        Err(_) => {
            // Fatal explicit rejection is acceptable; nothing may be written.
        }
    }
}

#[test]
fn parent_traversal_entries_never_escape() {
    let svc = service();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "dotdot-forward",
            format!("../{ESCAPE_MARK}.txt").into_bytes(),
        ),
        (
            "dotdot-backslash",
            format!("..\\{ESCAPE_MARK}.txt").into_bytes(),
        ),
        (
            "nested-dotdot-forward",
            format!("foo/../../{ESCAPE_MARK}.txt").into_bytes(),
        ),
        (
            "nested-dotdot-backslash",
            format!("foo\\..\\..\\{ESCAPE_MARK}.txt").into_bytes(),
        ),
        (
            "mixed-dotdot",
            format!("foo/..\\../{ESCAPE_MARK}.txt").into_bytes(),
        ),
        (
            "leading-dotdot-deep",
            format!("{ESCAPE_MARK}/../../../a.txt").into_bytes(),
        ),
        (
            "encoded-looking-dotdot",
            format!("....//{ESCAPE_MARK}.txt").into_bytes(),
        ),
    ];
    for (label, name) in cases {
        let area = format!("hostile/{label}");
        if !zip_or_skip(&svc, &area) {
            return;
        }
        run_with_neighbours(
            &svc,
            &area,
            Entry::stored_raw(&name, &b"escaped payload\n"[..]),
        );
    }
}

#[test]
fn absolute_path_entries_never_escape() {
    let svc = service();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("unix-root", format!("/{ESCAPE_MARK}.txt").into_bytes()),
        ("windows-root", format!("\\{ESCAPE_MARK}.txt").into_bytes()),
        (
            "drive-forward",
            format!("C:/{ESCAPE_MARK}.txt").into_bytes(),
        ),
        (
            "drive-backslash",
            format!("C:\\{ESCAPE_MARK}.txt").into_bytes(),
        ),
        (
            "drive-relative",
            format!("C:{ESCAPE_MARK}.txt").into_bytes(),
        ),
        (
            "unc",
            format!("\\\\server\\share\\{ESCAPE_MARK}.txt").into_bytes(),
        ),
        (
            "extended-prefix",
            format!("\\\\?\\C:\\{ESCAPE_MARK}.txt").into_bytes(),
        ),
    ];
    for (label, name) in cases {
        let area = format!("hostile/{label}");
        if !zip_or_skip(&svc, &area) {
            return;
        }
        run_with_neighbours(
            &svc,
            &area,
            Entry::stored_raw(&name, &b"escaped payload\n"[..]),
        );
    }
}

#[test]
fn windows_name_quirks_are_handled() {
    let svc = service();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("nul-byte", format!("evil\0{ESCAPE_MARK}.txt").into_bytes()),
        ("reserved-con", b"CON.txt".to_vec()),
        ("reserved-nul", b"sub/NUL".to_vec()),
        ("reserved-aux-nested", b"dir/AUX.txt".to_vec()),
        ("reserved-com1", b"COM1".to_vec()),
        ("trailing-dot", b"trail.txt.".to_vec()),
        ("trailing-space", b"trail2.txt ".to_vec()),
        ("alt-data-stream", b"stream.txt:hidden".to_vec()),
        ("empty-name", Vec::new()),
        ("dot", b".".to_vec()),
        ("dotdot", b"..".to_vec()),
        ("forward-slash-only", b"/".to_vec()),
        ("backslash-only", b"\\".to_vec()),
    ];
    for (label, name) in cases {
        let area = format!("hostile/{label}");
        if !zip_or_skip(&svc, &area) {
            return;
        }
        run_with_neighbours(
            &svc,
            &area,
            Entry::stored_raw(&name, &b"quirk payload\n"[..]),
        );
    }
}

#[test]
fn symlink_entries_are_not_followed_or_created_outside() {
    let svc = service();
    let area = "hostile/symlink-escape";
    if !zip_or_skip(&svc, area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let archive = td.path().join("symlink.zip");
    let entries = vec![
        Entry::stored("good.txt", &b"good\n"[..]),
        Entry::symlink("link", b"../outside-dir"),
        Entry::symlink("abslink", b"C:/Windows"),
        Entry::stored("link/pwn.txt", &b"write through symlink\n"[..]),
        Entry::stored("abslink/pwn.txt", &b"write through absolute symlink\n"[..]),
        Entry::stored("good2.txt", &b"good2\n"[..]),
    ];
    fs::write(&archive, build_zip(&entries)).expect("write symlink archive");

    let dest = td.path().join("dest");
    fs::create_dir_all(&dest).expect("create dest");
    match extract(&svc, &archive, &dest, ConflictPolicy::Fail, None) {
        Ok(outcome) => {
            assert!(
                !outcome.warnings.is_empty(),
                "[{area}] symlink entries produced no warnings"
            );
            let links: Vec<_> = collect_all_paths(&dest)
                .into_iter()
                .filter(|k| k.contains("@symlink"))
                .collect();
            assert!(
                links.is_empty(),
                "[{area}] symlink entries were materialised on disk: {links:?}"
            );
            let files = collect_files(&dest);
            assert_eq!(
                files.get("good.txt").map(|v| v.as_slice()),
                Some(&b"good\n"[..]),
                "[{area}] good.txt missing"
            );
            assert_eq!(
                files.get("good2.txt").map(|v| v.as_slice()),
                Some(&b"good2\n"[..]),
                "[{area}] good2.txt missing"
            );
            assert!(
                !dest.join("pwn.txt").exists(),
                "[{area}] link payload escaped into dest root"
            );
            // The symlink entries themselves were skipped, so `link` and
            // `abslink` are never links on disk. A later `link/pwn.txt` entry
            // may therefore land in an ordinary directory created inside
            // dest; that is safe as long as no link was materialised and
            // nothing appears outside dest.
            for dir_name in ["link", "abslink"] {
                let dir = dest.join(dir_name);
                if dir.exists() {
                    let meta = fs::symlink_metadata(&dir).expect("symlink_metadata");
                    assert!(
                        meta.is_dir() && !meta.file_type().is_symlink(),
                        "[{area}] {dir_name} was materialised as a link"
                    );
                }
            }
            // Nothing outside dest: the symlink target would be td/outside-dir.
            assert!(
                !td.path().join("outside-dir").exists(),
                "[{area}] symlink target directory was created"
            );
        }
        Err(e) => {
            let code = e.code().as_str();
            assert!(
                matches!(code, "E_SECURITY_ARCHIVE" | "E_CORRUPT_ARCHIVE" | "E_IO"),
                "[{area}] unexpected error: {e} ({code})"
            );
            assert!(
                collect_files(&dest).is_empty(),
                "[{area}] fatal error left files behind"
            );
        }
    }
    assert_no_temp_leftovers(&dest, area);
}

#[test]
fn duplicate_names_are_not_silently_accepted() {
    let svc = service();
    let area = "hostile/duplicate-names";
    if !zip_or_skip(&svc, area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let archive = td.path().join("dup.zip");
    let entries = vec![
        Entry::stored("same.txt", &b"first version\n"[..]),
        Entry::stored("same.txt", &b"second version\n"[..]),
        Entry::stored("same.txt", &b"third version\n"[..]),
    ];
    fs::write(&archive, build_zip(&entries)).expect("write dup zip");
    let _ = list(&svc, &archive, None);

    let dest = td.path().join("dest");
    fs::create_dir_all(&dest).expect("create dest");
    // With Fail policy the second/third copies conflict with the first and must
    // not silently overwrite it; any explicit policy outcome is fine as long as
    // the final file is one complete version and warnings explain the rest.
    match extract(&svc, &archive, &dest, ConflictPolicy::Fail, None) {
        Ok(outcome) => {
            let files = collect_files(&dest);
            let content = files
                .get("same.txt")
                .unwrap_or_else(|| panic!("[{area}] same.txt missing"));
            assert!(
                [
                    b"first version\n".as_slice(),
                    b"second version\n",
                    b"third version\n"
                ]
                .contains(&content.as_slice()),
                "[{area}] duplicate entry produced a mixed or torn file: {content:?}"
            );
            if outcome.entries_written > 1 {
                assert!(
                    !outcome.warnings.is_empty(),
                    "[{area}] duplicate names were overwritten silently with no warning"
                );
            }
        }
        Err(_) => assert!(
            collect_files(&dest).is_empty(),
            "[{area}] fatal error left files"
        ),
    }
    assert_no_temp_leftovers(&dest, area);
    assert_nothing_escaped(&td, &dest, &archive, area);
}

#[test]
fn bomb_like_ratio_is_bounded_or_reported() {
    // A 2 MiB all-zero file compresses to a few KiB; we only assert the product
    // does not panic and round-trips it, or refuses with an explicit error.
    let svc = service();
    let area = "hostile/zero-bomb-ratio";
    if !zip_or_skip(&svc, area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let archive = td.path().join("zeroes.zip");
    let zeros = vec![0u8; 2 * 1024 * 1024];
    fs::write(
        &archive,
        build_zip(&[Entry::stored("zeroes.bin", zeros.clone())]),
    )
    .expect("write zeroes zip");
    let dest = td.path().join("dest");
    match extract(&svc, &archive, &dest, ConflictPolicy::Fail, None) {
        Ok(outcome) => {
            let files = collect_files(&dest);
            assert_eq!(
                files.get("zeroes.bin"),
                Some(&zeros),
                "[{area}] zero payload corrupted"
            );
            assert_eq!(
                outcome.bytes_written as usize,
                zeros.len(),
                "[{area}] bytes_written mismatch"
            );
        }
        Err(e) => {
            let code = e.code().as_str();
            assert!(
                matches!(
                    code,
                    "E_SECURITY_ARCHIVE" | "E_LIMIT_EXCEEDED" | "E_CORRUPT_ARCHIVE"
                ),
                "[{area}] unexpected error: {e} ({code})"
            );
            assert!(
                collect_files(&dest).is_empty(),
                "[{area}] refused archive still left files"
            );
        }
    }
    assert_no_temp_leftovers(&dest, area);
}
