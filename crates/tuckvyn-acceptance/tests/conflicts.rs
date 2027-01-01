//! AC-3: conflict policy on extraction (Fail / Overwrite / Rename) and
//! overwrite handling on creation.
//!
//! The contract is "never lose the user's existing file": `Fail` keeps the
//! original and reports the entry, `Overwrite` replaces it atomically, `Rename`
//! keeps it and writes the new payload under a free name.

mod common;

use std::fs;
use std::path::Path;

use common::*;
use tempfile::TempDir;
use tuckvyn_app::{ArchiveService, ConflictPolicy};
use tuckvyn_core::{ArchiveError, FormatId};

const ORIGINAL: &[u8] = b"pre-existing user file, must survive Fail and Rename\n";
const ARCHIVED: &[u8] = b"payload from the archive\n";

fn setup(td: &TempDir) -> (std::path::PathBuf, std::path::PathBuf) {
    let src_dir = td.path().join("src");
    fs::create_dir_all(&src_dir).expect("create src");
    fs::write(src_dir.join("a.txt"), ARCHIVED).expect("write source");
    let archive = td.path().join("conflict.zip");
    let svc = service();
    // Archive the single file itself so the entry name is the top-level `a.txt`
    // that collides with the pre-existing file below (archiving the directory
    // would nest every entry under `src/`, where nothing conflicts).
    create(&svc, &[src_dir.join("a.txt")], &archive, FormatId::Zip).expect("create archive");
    let dest = td.path().join("dest");
    fs::create_dir_all(&dest).expect("create dest");
    fs::write(dest.join("a.txt"), ORIGINAL).expect("write pre-existing file");
    (archive, dest)
}

fn zip_or_skip(svc: &ArchiveService) -> bool {
    caps_or_skip("conflicts", svc, FormatId::Zip, true).is_some()
}

fn list_names(dest: &Path) -> Vec<String> {
    collect_files(dest).into_keys().collect()
}

#[test]
fn fail_keeps_the_existing_file() {
    let svc = service();
    if !zip_or_skip(&svc) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let (archive, dest) = setup(&td);

    let result = extract(&svc, &archive, &dest, ConflictPolicy::Fail, None);
    match result {
        Ok(outcome) => {
            assert!(
                !outcome.warnings.is_empty(),
                "Fail policy reported no warning for a conflicting entry"
            );
            assert_eq!(
                outcome.entries_written, 0,
                "Fail policy wrote an entry that should have been refused"
            );
        }
        Err(e) => assert!(
            matches!(e, ArchiveError::Conflict(_)),
            "Fail policy returned an unexpected error: {e} ({})",
            e.code().as_str()
        ),
    }
    assert_eq!(
        fs::read(dest.join("a.txt")).expect("read original"),
        ORIGINAL,
        "Fail policy overwrote the existing file"
    );
    assert_eq!(
        list_names(&dest),
        vec!["a.txt".to_string()],
        "Fail policy created extra files"
    );
    assert_no_temp_leftovers(&dest, "conflicts/fail");
}

#[test]
fn overwrite_replaces_the_existing_file() {
    let svc = service();
    if !zip_or_skip(&svc) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let (archive, dest) = setup(&td);

    extract(&svc, &archive, &dest, ConflictPolicy::Overwrite, None).expect("overwrite extract");
    assert_eq!(
        fs::read(dest.join("a.txt")).expect("read file"),
        ARCHIVED,
        "Overwrite policy did not replace the file"
    );
    assert_eq!(
        list_names(&dest),
        vec!["a.txt".to_string()],
        "Overwrite policy left duplicate files"
    );
    assert_no_temp_leftovers(&dest, "conflicts/overwrite");
}

#[test]
fn rename_keeps_both_files() {
    let svc = service();
    if !zip_or_skip(&svc) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let (archive, dest) = setup(&td);

    extract(&svc, &archive, &dest, ConflictPolicy::Rename, None).expect("rename extract");
    assert_eq!(
        fs::read(dest.join("a.txt")).expect("read original"),
        ORIGINAL,
        "Rename policy modified the existing file"
    );
    let files = collect_files(&dest);
    assert_eq!(
        files.len(),
        2,
        "Rename policy should leave the original plus one renamed copy, got {:?}",
        files.keys().collect::<Vec<_>>()
    );
    let (new_name, new_bytes) = files
        .iter()
        .find(|(name, _)| name.as_str() != "a.txt")
        .expect("a renamed copy");
    let base = new_name.rsplit('/').next().unwrap_or(new_name.as_str());
    assert!(
        base.starts_with("a (") || base.starts_with("a("),
        "renamed copy {new_name:?} does not follow the `name (n).ext` convention"
    );
    assert_eq!(
        new_bytes.as_slice(),
        ARCHIVED,
        "renamed copy has the wrong payload"
    );
    assert_no_temp_leftovers(&dest, "conflicts/rename");
}

#[test]
fn nested_entry_conflict_is_handled_per_entry() {
    let svc = service();
    if !zip_or_skip(&svc) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let src = td.path().join("src");
    fs::create_dir_all(src.join("sub")).expect("create src");
    fs::write(src.join("sub").join("one.txt"), b"one").expect("write one");
    fs::write(src.join("sub").join("two.txt"), b"two").expect("write two");
    let archive = td.path().join("nested.zip");
    create(&svc, &[src], &archive, FormatId::Zip).expect("create nested zip");

    let dest = td.path().join("dest");
    fs::create_dir_all(dest.join("src").join("sub")).expect("create dest");
    fs::write(dest.join("src").join("sub").join("one.txt"), ORIGINAL).expect("pre-existing");

    extract(&svc, &archive, &dest, ConflictPolicy::Overwrite, None).expect("overwrite nested");
    assert_eq!(
        fs::read(dest.join("src").join("sub").join("one.txt")).expect("one"),
        b"one",
        "conflicting nested entry was not replaced"
    );
    assert_eq!(
        fs::read(dest.join("src").join("sub").join("two.txt")).expect("two"),
        b"two",
        "non-conflicting nested entry was not written"
    );
}

#[test]
fn create_refuses_to_clobber_an_existing_archive() {
    let svc = service();
    if !zip_or_skip(&svc) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let src = td.path().join("src");
    fs::create_dir_all(&src).expect("create src");
    fs::write(src.join("f.txt"), b"first").expect("write");
    let archive = td.path().join("twice.zip");
    create(&svc, std::slice::from_ref(&src), &archive, FormatId::Zip).expect("first create");
    let before = fs::read(&archive).expect("read archive");

    let err = create(&svc, std::slice::from_ref(&src), &archive, FormatId::Zip)
        .expect_err("second create without overwrite must fail");
    assert!(
        matches!(err, ArchiveError::Conflict(_)),
        "create without overwrite returned an unexpected error: {err} ({})",
        err.code().as_str()
    );
    assert_eq!(
        fs::read(&archive).expect("read archive again"),
        before,
        "a refused create modified the existing archive"
    );

    let summary = create_with(&svc, &[src], &archive, FormatId::Zip, None, true)
        .expect("create with overwrite=true");
    assert!(
        summary.entries > 0,
        "overwriting create reported no entries"
    );
    // The overwritten archive must be a complete, readable archive again (raw
    // bytes are not compared: header timestamps may legitimately differ).
    let listed = list(&svc, &archive, None).expect("list after overwrite");
    assert!(
        file_entries(&listed).contains_key("src/f.txt"),
        "overwritten archive lost an entry: {:?}",
        file_entries(&listed).keys().collect::<Vec<_>>()
    );
    let report = test_archive(&svc, &archive, None).expect("test after overwrite");
    assert!(report.ok, "overwritten archive failed verification");
}
