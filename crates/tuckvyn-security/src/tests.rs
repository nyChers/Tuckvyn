//! Behavioural tests for [`ExtractSession`] that do not depend on any archive
//! format: fake `EntryMeta` values and in-memory readers exercise name
//! validation, link policy, conflicts, read failures, quotas, cancellation and
//! progress reporting.

use std::fs;
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use tuckvyn_core::{
    ArchPath, ArchiveError, EntryId, EntryKind, EntryMeta, ErrorCode, SecurityError,
};
use tuckvyn_platform::PARTIAL_PREFIX;

use crate::{
    ConflictPolicy, EntryStatus, ExtractPolicy, ExtractProgress, ExtractSession, ExtractStats,
};

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempRoot(PathBuf);

impl TempRoot {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "tuckvyn-security-test-{tag}-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn file_meta(id: u64, name: &str, len: usize) -> EntryMeta {
    let mut m = EntryMeta::new(EntryId(id), ArchPath::from_utf8(name), EntryKind::File);
    m.size = Some(len as u64);
    m
}

fn dir_meta(id: u64, name: &str) -> EntryMeta {
    EntryMeta::new(EntryId(id), ArchPath::from_utf8(name), EntryKind::Dir)
}

fn link_meta(id: u64, name: &str, kind: EntryKind) -> EntryMeta {
    EntryMeta::new(EntryId(id), ArchPath::from_utf8(name), kind)
}

fn extract(
    session: &mut ExtractSession,
    meta: &EntryMeta,
    data: &[u8],
) -> Result<EntryStatus, ArchiveError> {
    let mut reader = Cursor::new(data.to_vec());
    session.extract_entry(meta, &mut reader, &|| false, &mut |_| {})
}

fn assert_no_partials_recursive(dir: &Path) {
    if !dir.exists() {
        return;
    }
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        assert!(
            !name.to_string_lossy().starts_with(PARTIAL_PREFIX),
            "staging artifact left behind: {}",
            entry.path().display()
        );
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            assert_no_partials_recursive(&entry.path());
        }
    }
}

struct FailingReader {
    data: Vec<u8>,
    sent: usize,
    fail_at: usize,
}

impl Read for FailingReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.sent >= self.fail_at {
            return Err(io::Error::other("crc mismatch"));
        }
        let n = std::cmp::min(buf.len(), self.fail_at - self.sent);
        buf[..n].copy_from_slice(&self.data[self.sent..self.sent + n]);
        self.sent += n;
        Ok(n)
    }
}

struct CancelAfterFirstRead {
    remaining: usize,
    flag: Arc<AtomicBool>,
}

impl Read for CancelAfterFirstRead {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = std::cmp::min(buf.len(), std::cmp::min(self.remaining, 8));
        if n == 0 {
            return Ok(0);
        }
        for b in &mut buf[..n] {
            *b = b'x';
        }
        self.remaining -= n;
        self.flag.store(true, Ordering::SeqCst);
        Ok(n)
    }
}

#[cfg(unix)]
fn try_symlink_file(src: &Path, dst: &Path) -> bool {
    std::os::unix::fs::symlink(src, dst).is_ok()
}

#[cfg(windows)]
fn try_symlink_file(src: &Path, dst: &Path) -> bool {
    std::os::windows::fs::symlink_file(src, dst).is_ok()
}

#[cfg(unix)]
fn try_symlink_dir(src: &Path, dst: &Path) -> bool {
    std::os::unix::fs::symlink(src, dst).is_ok()
}

#[cfg(windows)]
fn try_symlink_dir(src: &Path, dst: &Path) -> bool {
    std::os::windows::fs::symlink_dir(src, dst).is_ok()
}

#[test]
fn extracts_nested_file_and_reports_progress() {
    let root = TempRoot::new("nested");
    let dest = root.path().join("out");
    let mut session = ExtractSession::new(&dest, ExtractPolicy::default()).unwrap();
    session.set_expected_entries(1).unwrap();

    let mut snaps: Vec<ExtractProgress> = Vec::new();
    let meta = file_meta(1, "dir/sub/hello.txt", 5);
    let mut reader = Cursor::new(b"hello".to_vec());
    let status = session
        .extract_entry(&meta, &mut reader, &|| false, &mut |p| {
            snaps.push(p.clone())
        })
        .unwrap();

    assert_eq!(status, EntryStatus::Written(5));
    assert_eq!(
        fs::read(dest.join("dir").join("sub").join("hello.txt")).unwrap(),
        b"hello"
    );
    let stats = session.stats();
    assert_eq!(stats.entries_written, 1);
    assert_eq!(stats.entries_failed, 0);
    assert_eq!(stats.entries_skipped, 0);
    assert_eq!(stats.bytes_written, 5);
    assert!(stats.warnings.is_empty(), "{:?}", stats.warnings);
    assert!(stats.failures.is_empty());

    assert!(!snaps.is_empty());
    assert!(
        snaps
            .iter()
            .any(|p| p.current.as_deref() == Some("dir/sub/hello.txt"))
    );
    let last = snaps.last().unwrap();
    assert_eq!(last.entries_done, 1);
    assert_eq!(last.entries_total, Some(1));
    assert_eq!(last.bytes_done, 5);
    assert_no_partials_recursive(&dest);
}

#[test]
fn backslash_names_become_nested_directories() {
    let root = TempRoot::new("backslash");
    let dest = root.path().join("out");
    let mut session = ExtractSession::new(&dest, ExtractPolicy::default()).unwrap();
    let meta = file_meta(1, "a\\b\\c.txt", 3);
    assert_eq!(
        extract(&mut session, &meta, b"abc").unwrap(),
        EntryStatus::Written(3)
    );
    assert_eq!(
        fs::read(dest.join("a").join("b").join("c.txt")).unwrap(),
        b"abc"
    );
    assert_no_partials_recursive(&dest);
}

#[test]
fn traversal_absolute_and_windows_names_are_rejected_without_writes() {
    let root = TempRoot::new("malicious");
    let dest = root.path().join("out");
    let mut session = ExtractSession::new(&dest, ExtractPolicy::default()).unwrap();
    let names = [
        ("../evil.txt", "E_SECURITY_PATH_TRAVERSAL"),
        ("a/../../evil.txt", "E_SECURITY_PATH_TRAVERSAL"),
        ("..\\evil.txt", "E_SECURITY_PATH_TRAVERSAL"),
        ("/evil.txt", "E_SECURITY_ABSOLUTE_PATH"),
        ("\\evil.txt", "E_SECURITY_ABSOLUTE_PATH"),
        ("C:\\evil.txt", "E_SECURITY_ABSOLUTE_PATH"),
        ("C:evil.txt", "E_SECURITY_ABSOLUTE_PATH"),
        ("CON", "E_SECURITY_DEVICE_NAME"),
        ("dir/nul.txt", "E_SECURITY_DEVICE_NAME"),
        ("COM1", "E_SECURITY_DEVICE_NAME"),
        ("file:stream.txt", "E_SECURITY_ADS"),
        ("a:b.txt", "E_SECURITY_ABSOLUTE_PATH"),
        ("trailing.", "E_SECURITY_WINDOWS_NAME_INVALID"),
        ("trailing ", "E_SECURITY_WINDOWS_NAME_INVALID"),
        ("", "E_SECURITY_INVALID_NAME"),
        (".", "E_SECURITY_INVALID_NAME"),
        ("a//b.txt", "E_SECURITY_INVALID_NAME"),
    ];
    for (i, (name, _expected_code)) in names.iter().enumerate() {
        let meta = file_meta(i as u64, name, 4);
        let status = extract(&mut session, &meta, b"evil").unwrap();
        assert_eq!(status, EntryStatus::Skipped, "name {name:?}");
    }
    // NUL and control characters cannot be represented as valid archive names,
    // but a decoded name may still contain them.
    for (i, (name, expected_code)) in [
        ("a\0b.txt", "E_SECURITY_NUL"),
        ("a\nb.txt", "E_SECURITY_CONTROL_CHAR"),
        ("a\x01b.txt", "E_SECURITY_CONTROL_CHAR"),
    ]
    .iter()
    .enumerate()
    {
        let meta = file_meta(100 + i as u64, name, 4);
        assert_eq!(
            extract(&mut session, &meta, b"evil").unwrap(),
            EntryStatus::Skipped
        );
        let _ = expected_code;
    }

    let stats = session.stats();
    assert_eq!(stats.entries_written, 0);
    assert_eq!(stats.entries_failed, 0);
    assert_eq!(stats.entries_skipped, names.len() + 3);
    assert_eq!(stats.bytes_written, 0);
    assert!(stats.failures.is_empty());
    for (_, expected_code) in names {
        assert!(
            stats.warnings.iter().any(|w| w.contains(expected_code)),
            "missing warning {expected_code}: {:?}",
            stats.warnings
        );
    }
    assert!(stats.warnings.iter().any(|w| w.contains("E_SECURITY_NUL")));
    assert!(
        stats
            .warnings
            .iter()
            .any(|w| w.contains("E_SECURITY_CONTROL_CHAR"))
    );
    // Nothing was created anywhere (in particular no sibling escape).
    assert!(!root.path().join("evil.txt").exists());
    assert!(!root.path().join("out-evil").exists());
    assert!(
        fs::read_dir(&dest).unwrap().next().is_none(),
        "destination must stay empty"
    );
}

#[test]
fn links_and_special_entries_are_skipped_with_warning() {
    let root = TempRoot::new("links");
    let dest = root.path().join("out");
    let mut session = ExtractSession::new(&dest, ExtractPolicy::default()).unwrap();
    let kinds = [
        EntryKind::Symlink {
            target: ArchPath::from_utf8("/etc/passwd"),
        },
        EntryKind::Hardlink {
            target: ArchPath::from_utf8("../outside"),
        },
        EntryKind::Other,
    ];
    for (i, kind) in kinds.into_iter().enumerate() {
        let meta = link_meta(i as u64, &format!("entry{i}"), kind);
        assert_eq!(
            extract(&mut session, &meta, b"payload").unwrap(),
            EntryStatus::Skipped
        );
    }
    let stats = session.stats();
    assert_eq!(stats.entries_skipped, 3);
    assert_eq!(stats.entries_written, 0);
    assert_eq!(stats.entries_failed, 0);
    assert!(
        stats
            .warnings
            .iter()
            .all(|w| w.contains("E_SECURITY_LINK_NOT_ALLOWED"))
    );
    assert!(stats.warnings.iter().any(|w| w.contains("symbolic link")));
    assert!(stats.warnings.iter().any(|w| w.contains("hard link")));
    assert!(fs::read_dir(&dest).unwrap().next().is_none());
    assert_no_partials_recursive(&dest);
}

#[test]
fn conflict_fail_keeps_existing_and_records_failure() {
    let root = TempRoot::new("fail");
    let dest = root.path().join("out");
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("file.txt"), b"old").unwrap();
    let mut session = ExtractSession::new(&dest, ExtractPolicy::default()).unwrap();

    let meta = file_meta(1, "file.txt", 3);
    assert_eq!(
        extract(&mut session, &meta, b"new").unwrap(),
        EntryStatus::Failed
    );
    assert_eq!(fs::read(dest.join("file.txt")).unwrap(), b"old");
    let stats = session.stats();
    assert_eq!(stats.entries_failed, 1);
    assert_eq!(stats.entries_written, 0);
    assert_eq!(stats.bytes_written, 0);
    assert_eq!(stats.failures.len(), 1);
    assert_eq!(stats.failures[0].name, "file.txt");
    assert_eq!(stats.failures[0].code, ErrorCode::CONFLICT);
    assert!(stats.warnings.iter().any(|w| w.contains("E_CONFLICT")));
    assert_no_partials_recursive(&dest);
}

#[test]
fn conflict_overwrite_atomically_replaces_file() {
    let root = TempRoot::new("overwrite");
    let dest = root.path().join("out");
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("file.txt"), b"a much longer old content").unwrap();
    let policy = ExtractPolicy::default().with_conflict(ConflictPolicy::Overwrite);
    let mut session = ExtractSession::new(&dest, policy).unwrap();

    let meta = file_meta(1, "file.txt", 3);
    assert_eq!(
        extract(&mut session, &meta, b"new").unwrap(),
        EntryStatus::Written(3)
    );
    assert_eq!(fs::read(dest.join("file.txt")).unwrap(), b"new");
    assert_eq!(session.stats().entries_failed, 0);
    assert_eq!(session.stats().bytes_written, 3);
    assert_no_partials_recursive(&dest);
}

#[test]
fn overwrite_never_replaces_a_directory() {
    let root = TempRoot::new("overwrite-dir");
    let dest = root.path().join("out");
    fs::create_dir_all(dest.join("target")).unwrap();
    fs::write(dest.join("target").join("keep.txt"), b"keep").unwrap();
    let policy = ExtractPolicy::default().with_conflict(ConflictPolicy::Overwrite);
    let mut session = ExtractSession::new(&dest, policy).unwrap();

    let meta = file_meta(1, "target", 3);
    assert_eq!(
        extract(&mut session, &meta, b"new").unwrap(),
        EntryStatus::Failed
    );
    assert!(dest.join("target").is_dir());
    assert_eq!(
        fs::read(dest.join("target").join("keep.txt")).unwrap(),
        b"keep"
    );
    assert_eq!(session.stats().failures[0].code, ErrorCode::CONFLICT);
    assert_no_partials_recursive(&dest);
}

#[test]
fn conflict_rename_picks_free_names_for_files_and_dirs() {
    let root = TempRoot::new("rename");
    let dest = root.path().join("out");
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("report.txt"), b"old").unwrap();
    fs::create_dir_all(dest.join("folder")).unwrap();
    fs::write(dest.join("folder").join("inside.txt"), b"inside").unwrap();
    let policy = ExtractPolicy::default().with_conflict(ConflictPolicy::Rename);
    let mut session = ExtractSession::new(&dest, policy).unwrap();

    let meta = file_meta(1, "report.txt", 3);
    assert_eq!(
        extract(&mut session, &meta, b"new").unwrap(),
        EntryStatus::Written(3)
    );
    assert_eq!(fs::read(dest.join("report.txt")).unwrap(), b"old");
    assert_eq!(fs::read(dest.join("report (2).txt")).unwrap(), b"new");

    assert_eq!(
        extract(&mut session, &meta, b"new2").unwrap(),
        EntryStatus::Written(4)
    );
    assert_eq!(fs::read(dest.join("report (3).txt")).unwrap(), b"new2");

    let dir = dir_meta(2, "folder/");
    assert_eq!(
        extract(&mut session, &dir, b"").unwrap(),
        EntryStatus::Written(0)
    );
    assert!(dest.join("folder").join("inside.txt").exists());
    assert!(dest.join("folder (2)").is_dir());
    assert!(!dest.join("folder (2)").join("inside.txt").exists());
    assert_eq!(session.stats().entries_written, 3);
    assert_eq!(session.stats().entries_failed, 0);
    assert_no_partials_recursive(&dest);
}

#[test]
fn read_failure_mid_stream_discards_staging_file() {
    let root = TempRoot::new("readerr");
    let dest = root.path().join("out");
    let mut session = ExtractSession::new(&dest, ExtractPolicy::default()).unwrap();

    let data = vec![b'x'; 200_000];
    let meta = file_meta(1, "bad.bin", data.len());
    let mut reader = FailingReader {
        data,
        sent: 0,
        fail_at: 100_000,
    };
    let status = session
        .extract_entry(&meta, &mut reader, &|| false, &mut |_| {})
        .unwrap();
    assert_eq!(status, EntryStatus::Failed);
    assert!(!dest.join("bad.bin").exists());
    let stats = session.stats();
    assert_eq!(stats.entries_failed, 1);
    assert_eq!(stats.entries_written, 0);
    assert_eq!(stats.bytes_written, 0);
    assert_eq!(stats.failures[0].code, ErrorCode::CORRUPT_ARCHIVE);
    assert!(
        stats
            .warnings
            .iter()
            .any(|w| w.contains("E_CORRUPT_ARCHIVE"))
    );
    assert_no_partials_recursive(&dest);
    assert!(fs::read_dir(&dest).unwrap().next().is_none());
}

#[test]
fn entry_byte_quota_aborts_and_leaves_nothing() {
    let root = TempRoot::new("quota-entry");
    let dest = root.path().join("out");
    let policy = ExtractPolicy {
        max_entry_bytes: 8,
        ..ExtractPolicy::default()
    };
    let mut session = ExtractSession::new(&dest, policy).unwrap();

    let meta = file_meta(1, "big.bin", 20);
    let err = extract(&mut session, &meta, &[b'a'; 20]).unwrap_err();
    assert!(
        matches!(err, ArchiveError::Security(SecurityError::QuotaEntry)),
        "{err:?}"
    );
    assert_eq!(err.code(), ErrorCode("E_LIMIT_ENTRY_BYTES"));
    assert!(!dest.join("big.bin").exists());
    assert_no_partials_recursive(&dest);
    assert!(fs::read_dir(&dest).unwrap().next().is_none());

    // exactly at the limit is fine
    let meta = file_meta(2, "ok.bin", 8);
    assert_eq!(
        extract(&mut session, &meta, &[b'b'; 8]).unwrap(),
        EntryStatus::Written(8)
    );
    assert_eq!(fs::read(dest.join("ok.bin")).unwrap().len(), 8);
}

#[test]
fn total_byte_quota_sums_committed_entries() {
    let root = TempRoot::new("quota-total");
    let dest = root.path().join("out");
    let policy = ExtractPolicy {
        max_total_bytes: 10,
        ..ExtractPolicy::default()
    };
    let mut session = ExtractSession::new(&dest, policy).unwrap();

    let first = file_meta(1, "a.bin", 6);
    assert_eq!(
        extract(&mut session, &first, &[b'a'; 6]).unwrap(),
        EntryStatus::Written(6)
    );

    let second = file_meta(2, "b.bin", 6);
    let err = extract(&mut session, &second, &[b'b'; 6]).unwrap_err();
    assert!(
        matches!(err, ArchiveError::Security(SecurityError::QuotaTotal)),
        "{err:?}"
    );
    assert_eq!(err.code(), ErrorCode("E_LIMIT_TOTAL_BYTES"));

    assert_eq!(fs::read(dest.join("a.bin")).unwrap(), vec![b'a'; 6]);
    assert!(!dest.join("b.bin").exists());
    assert_no_partials_recursive(&dest);
    assert_eq!(session.stats().bytes_written, 6);
    assert_eq!(session.stats().entries_written, 1);
}

#[test]
fn entry_count_quota_is_enforced_up_front_and_during_extraction() {
    let root = TempRoot::new("quota-entries");
    let dest = root.path().join("out");
    let policy = ExtractPolicy {
        max_entries: 2,
        ..ExtractPolicy::default()
    };
    let mut session = ExtractSession::new(&dest, policy).unwrap();

    let err = session.set_expected_entries(3).unwrap_err();
    assert!(matches!(
        err,
        ArchiveError::Security(SecurityError::TooManyEntries)
    ));
    session.set_expected_entries(2).unwrap();

    for i in 0..2u64 {
        let meta = file_meta(i, &format!("f{i}.txt"), 1);
        assert_eq!(
            extract(&mut session, &meta, b"x").unwrap(),
            EntryStatus::Written(1)
        );
    }
    let third = file_meta(3, "f3.txt", 1);
    let err = extract(&mut session, &third, b"x").unwrap_err();
    assert!(
        matches!(err, ArchiveError::Security(SecurityError::TooManyEntries)),
        "{err:?}"
    );
    assert!(!dest.join("f3.txt").exists());
    assert_eq!(session.stats().entries_written, 2);
    assert_no_partials_recursive(&dest);
}

#[test]
fn max_depth_is_applied_from_policy() {
    let root = TempRoot::new("depth");
    let dest = root.path().join("out");
    let policy = ExtractPolicy {
        max_depth: 2,
        ..ExtractPolicy::default()
    };
    let mut session = ExtractSession::new(&dest, policy).unwrap();

    let too_deep = file_meta(1, "a/b/c.txt", 1);
    assert_eq!(
        extract(&mut session, &too_deep, b"x").unwrap(),
        EntryStatus::Skipped
    );
    assert!(
        session
            .stats()
            .warnings
            .iter()
            .any(|w| w.contains("E_SECURITY_TOO_DEEP"))
    );
    assert!(!dest.join("a").exists());

    let ok = file_meta(2, "a/b.txt", 1);
    assert_eq!(
        extract(&mut session, &ok, b"x").unwrap(),
        EntryStatus::Written(1)
    );
    assert!(dest.join("a").join("b.txt").exists());
}

#[test]
fn cancelled_before_start_extracts_nothing() {
    let root = TempRoot::new("cancel-pre");
    let dest = root.path().join("out");
    let mut session = ExtractSession::new(&dest, ExtractPolicy::default()).unwrap();
    let meta = file_meta(1, "a.txt", 3);
    let mut reader = Cursor::new(b"abc".to_vec());
    let err = session
        .extract_entry(&meta, &mut reader, &|| true, &mut |_| {})
        .unwrap_err();
    assert!(matches!(err, ArchiveError::Cancelled));
    assert!(!dest.join("a.txt").exists());
    assert_no_partials_recursive(&dest);
    let stats = session.into_stats();
    assert_eq!(stats.entries_written, 0);
    assert_eq!(stats.entries_failed, 0);
    assert_eq!(stats.entries_skipped, 0);
}

#[test]
fn cancel_mid_stream_discards_staging_and_keeps_no_final_file() {
    let root = TempRoot::new("cancel-mid");
    let dest = root.path().join("out");
    let mut session = ExtractSession::new(&dest, ExtractPolicy::default()).unwrap();
    let flag = Arc::new(AtomicBool::new(false));
    let meta = file_meta(1, "big.bin", 100_000);
    let mut reader = CancelAfterFirstRead {
        remaining: 100_000,
        flag: flag.clone(),
    };
    let cancel_flag = flag.clone();
    let err = session
        .extract_entry(
            &meta,
            &mut reader,
            &move || cancel_flag.load(Ordering::SeqCst),
            &mut |_| {},
        )
        .unwrap_err();
    assert!(matches!(err, ArchiveError::Cancelled), "{err:?}");
    assert!(!dest.join("big.bin").exists());
    assert_no_partials_recursive(&dest);
    assert!(fs::read_dir(&dest).unwrap().next().is_none());
    assert_eq!(session.stats().bytes_written, 0);
}

#[test]
fn existing_symlink_at_target_is_never_followed_or_replaced() {
    let root = TempRoot::new("target-link");
    let dest = root.path().join("out");
    fs::create_dir_all(&dest).unwrap();
    let outside = root.path().join("outside.txt");
    fs::write(&outside, b"old").unwrap();
    let link = dest.join("link.txt");
    if !try_symlink_file(&outside, &link) {
        // Windows without symlink privilege: nothing to test here.
        return;
    }
    for conflict in [
        ConflictPolicy::Fail,
        ConflictPolicy::Overwrite,
        ConflictPolicy::Rename,
    ] {
        let policy = ExtractPolicy::default().with_conflict(conflict);
        let mut session = ExtractSession::new(&dest, policy).unwrap();
        let meta = file_meta(1, "link.txt", 3);
        assert_eq!(
            extract(&mut session, &meta, b"new").unwrap(),
            EntryStatus::Failed
        );
        let stats = session.stats();
        assert!(
            stats
                .warnings
                .iter()
                .any(|w| w.contains("E_SECURITY_LINK_IN_TARGET")),
            "{conflict:?}: {:?}",
            stats.warnings
        );
        assert_eq!(
            fs::read(&outside).unwrap(),
            b"old",
            "policy {conflict:?} must not write through a link"
        );
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_no_partials_recursive(&dest);
    }
}

#[test]
fn symlinked_directory_component_is_refused() {
    let root = TempRoot::new("dir-link");
    let dest = root.path().join("out");
    fs::create_dir_all(&dest).unwrap();
    let outside_dir = root.path().join("outside");
    fs::create_dir_all(&outside_dir).unwrap();
    let link_dir = dest.join("linked");
    if !try_symlink_dir(&outside_dir, &link_dir) {
        return;
    }
    let mut session = ExtractSession::new(&dest, ExtractPolicy::default()).unwrap();
    let meta = file_meta(1, "linked/evil.txt", 4);
    assert_eq!(
        extract(&mut session, &meta, b"evil").unwrap(),
        EntryStatus::Failed
    );
    assert!(!outside_dir.join("evil.txt").exists());
    assert!(
        session
            .stats()
            .warnings
            .iter()
            .any(|w| w.contains("E_SECURITY_LINK_IN_TARGET"))
    );
    assert_no_partials_recursive(&dest);
}

#[test]
fn directory_entries_create_and_merge() {
    let root = TempRoot::new("dirs");
    let dest = root.path().join("out");
    let mut session = ExtractSession::new(&dest, ExtractPolicy::default()).unwrap();

    let meta = dir_meta(1, "a/b/");
    assert_eq!(
        extract(&mut session, &meta, b"").unwrap(),
        EntryStatus::Written(0)
    );
    assert!(dest.join("a").join("b").is_dir());
    // Extracting the same directory again merges under Fail/Overwrite.
    assert_eq!(
        extract(&mut session, &meta, b"").unwrap(),
        EntryStatus::Written(0)
    );
    assert!(dest.join("a").join("b").is_dir());

    let file = file_meta(2, "a/b/c.txt", 2);
    assert_eq!(
        extract(&mut session, &file, b"hi").unwrap(),
        EntryStatus::Written(2)
    );
    assert_eq!(
        fs::read(dest.join("a").join("b").join("c.txt")).unwrap(),
        b"hi"
    );
    let stats = session.stats();
    assert_eq!(stats.entries_written, 3);
    assert_eq!(stats.entries_failed, 0);
    assert_eq!(stats.bytes_written, 2);
    assert_no_partials_recursive(&dest);
}

#[test]
fn directory_entry_onto_existing_file_follows_conflict_policy() {
    for (policy, expect_renamed) in [
        (ConflictPolicy::Fail, false),
        (ConflictPolicy::Overwrite, false),
        (ConflictPolicy::Rename, true),
    ] {
        let root = TempRoot::new("dir-conflict");
        let dest = root.path().join("out");
        fs::create_dir_all(&dest).unwrap();
        fs::write(dest.join("sub"), b"file-content").unwrap();
        let mut session =
            ExtractSession::new(&dest, ExtractPolicy::default().with_conflict(policy)).unwrap();
        let meta = dir_meta(1, "sub/");
        let status = extract(&mut session, &meta, b"").unwrap();
        assert_eq!(fs::read(dest.join("sub")).unwrap(), b"file-content");
        if expect_renamed {
            assert_eq!(status, EntryStatus::Written(0));
            assert!(dest.join("sub (2)").is_dir());
        } else {
            assert_eq!(status, EntryStatus::Failed);
            assert!(!dest.join("sub (2)").exists());
            assert_eq!(session.stats().failures[0].code, ErrorCode::CONFLICT);
        }
    }
}

#[test]
fn file_under_a_path_component_that_is_a_file_fails() {
    let root = TempRoot::new("parent-file");
    let dest = root.path().join("out");
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("x"), b"keep").unwrap();
    let session = ExtractSession::new(&dest, ExtractPolicy::default()).unwrap();
    for policy in [
        ConflictPolicy::Fail,
        ConflictPolicy::Overwrite,
        ConflictPolicy::Rename,
    ] {
        let mut session2 =
            ExtractSession::new(&dest, ExtractPolicy::default().with_conflict(policy)).unwrap();
        let meta = file_meta(1, "x/y.txt", 3);
        assert_eq!(
            extract(&mut session2, &meta, b"new").unwrap(),
            EntryStatus::Failed
        );
        assert_eq!(fs::read(dest.join("x")).unwrap(), b"keep");
    }
    // the first session was never used; keep it alive meaningfully
    let _ = session.stats();
    assert_no_partials_recursive(&dest);
}

#[test]
fn record_entry_error_counts_and_reports() {
    let root = TempRoot::new("open-fail");
    let dest = root.path().join("out");
    let policy = ExtractPolicy {
        max_entries: 1,
        ..ExtractPolicy::default()
    };
    let mut session = ExtractSession::new(&dest, policy).unwrap();
    let meta = file_meta(1, "encrypted.bin", 10);
    let mut snaps = Vec::new();
    session
        .record_entry_error(&meta, &ArchiveError::corrupt("boom"), &mut |p| {
            snaps.push(p.clone())
        })
        .unwrap();
    let stats: ExtractStats = session.stats().clone();
    assert_eq!(stats.entries_failed, 1);
    assert_eq!(stats.failures[0].code, ErrorCode::CORRUPT_ARCHIVE);
    assert!(stats.failures[0].message.contains("could not open entry"));
    assert_eq!(snaps.last().unwrap().entries_done, 1);
    assert_eq!(
        snaps.last().unwrap().current.as_deref(),
        Some("encrypted.bin")
    );

    let err = session
        .record_entry_error(&meta, &ArchiveError::corrupt("again"), &mut |_| {})
        .unwrap_err();
    assert!(matches!(
        err,
        ArchiveError::Security(SecurityError::TooManyEntries)
    ));
    assert_no_partials_recursive(&dest);
}

#[test]
fn entry_error_code_helper_agrees_with_error_codes() {
    let err = ArchiveError::Security(SecurityError::LinkInTarget);
    assert_eq!(err.code().as_str(), "E_SECURITY_LINK_IN_TARGET");
}
