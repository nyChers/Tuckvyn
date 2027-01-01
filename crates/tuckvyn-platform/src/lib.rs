//! Tuckvyn platform primitives.
//!
//! v0.1 covers the filesystem pieces the security pipeline and the application
//! engine need:
//!
//! * [`atomic_rename_replace`] – atomically move `src` onto `dst`, replacing an
//!   existing destination file (Windows: `MoveFileExW` with
//!   `MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH`, Unix: `rename`).
//! * [`atomic_rename_noreplace`] – atomically move `src` to `dst` but fail with
//!   `ErrorKind::AlreadyExists` when `dst` exists; existing files are never
//!   replaced.
//! * [`unique_partial_path`] / [`create_partial_file`] – unique sibling staging
//!   names (`<dir>/.tuckvyn-partial-<id>`), created with `create_new`.
//! * [`sweep_stale_partials`] – best-effort cleanup of abandoned staging files
//!   and owner-marked staging directories older than `max_age`.
//! * [`is_link_or_reparse`] – detects symlinks and Windows reparse points.
//!
//! All functions operate on the local filesystem synchronously; nothing here
//! spawns external processes.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Prefix of every private staging file created by Tuckvyn.
pub const PARTIAL_PREFIX: &str = ".tuckvyn-partial-";
/// Name of the owner marker file inside an owned staging directory.
pub const OWNER_MARKER: &str = ".tuckvyn-owner";
/// Magic first line of an owner marker written by this version.
pub const OWNER_MARKER_MAGIC: &str = "tuckvyn-owner-v1";

static PARTIAL_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A fresh, process-unique sibling path for a staging file in `dir`.
///
/// The path is not created; use [`create_partial_file`] when an exclusively
/// created file (and its handle) is needed, or pass the path to a writer that
/// creates/truncates it itself.
pub fn unique_partial_path(dir: &Path) -> PathBuf {
    let seq = PARTIAL_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    dir.join(format!(
        "{PARTIAL_PREFIX}{}-{}-{nanos}",
        std::process::id(),
        seq
    ))
}

/// Create a private staging file in `dir` with `create_new(true)` semantics.
///
/// On Unix the file is created with mode `0600`. Retries a few times when a
/// name collision occurs. Returns the path and the open handle.
pub fn create_partial_file(dir: &Path) -> io::Result<(PathBuf, File)> {
    let mut last_err = None;
    for _ in 0..32 {
        let path = unique_partial_path(dir);
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                last_err = Some(e);
                continue;
            }
            Err(e) => return Err(e),
        }
    }
    Err(last_err.unwrap_or_else(|| io::Error::other("could not allocate a staging file name")))
}

/// Atomically replace `dst` with `src` (both on the same filesystem).
///
/// Windows: `MoveFileExW(src, dst, MOVEFILE_REPLACE_EXISTING |
/// MOVEFILE_WRITE_THROUGH)`. Unix: `rename(2)`.
pub fn atomic_rename_replace(src: &Path, dst: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        win::move_file_ex(src, dst, win::REPLACE)
    }
    #[cfg(not(windows))]
    {
        fs::rename(src, dst)
    }
}

/// Atomically move `src` to `dst` only if `dst` does not exist.
///
/// Returns `ErrorKind::AlreadyExists` when `dst` exists; the existing
/// destination is never modified and `src` is left in place.
///
/// Windows: `MoveFileExW` without `MOVEFILE_REPLACE_EXISTING`.
/// Unix: `link(2)` + `unlink(2)` on the source (atomic no-replace semantics
/// for files on the same filesystem).
pub fn atomic_rename_noreplace(src: &Path, dst: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        win::move_file_ex(src, dst, 0)
    }
    #[cfg(not(windows))]
    {
        match fs::hard_link(src, dst) {
            Ok(()) => {
                // The destination now exists atomically; removing the source is
                // best-effort and does not affect the outcome of the move.
                let _ = fs::remove_file(src);
                Ok(())
            }
            Err(e) => Err(e),
        }
    }
}

/// Best-effort flush of a directory entry after a rename (Unix only; no-op on
/// Windows where `MOVEFILE_WRITE_THROUGH` already covers the rename).
pub fn sync_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        let f = File::open(dir)?;
        f.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        Ok(())
    }
}

/// True when `meta` describes a symlink or a Windows reparse point (junction,
/// mount point, symbolic link, ...). On other platforms this is `is_symlink`.
pub fn is_link_or_reparse(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Result of a best-effort [`sweep_stale_partials`] pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SweepReport {
    /// Stale staging files removed.
    pub removed_files: usize,
    /// Stale owner-marked staging directories removed.
    pub removed_dirs: usize,
    /// Entries that were too young, not owned by Tuckvyn, or not plain files.
    pub skipped: usize,
    /// Removal/stat errors that were ignored (best-effort).
    pub errors: usize,
}

impl SweepReport {
    pub fn removed_total(&self) -> usize {
        self.removed_files + self.removed_dirs
    }
}

fn is_stale(path: &Path, max_age: Duration) -> bool {
    match fs::symlink_metadata(path).and_then(|m| m.modified()) {
        Ok(modified) => match SystemTime::now().duration_since(modified) {
            Ok(age) => age >= max_age,
            Err(_) => false,
        },
        Err(_) => false,
    }
}

/// Remove abandoned Tuckvyn staging artifacts in `dir` older than `max_age`.
///
/// Only entries whose name starts with [`PARTIAL_PREFIX`] are considered:
///
/// * regular files (never symlinks/reparse points) are removed when stale;
/// * directories are removed only when they are not links/reparse points,
///   contain a regular file named [`OWNER_MARKER`] whose first line starts with
///   [`OWNER_MARKER_MAGIC`], and are stale;
/// * anything else is counted as `skipped` and left untouched.
///
/// This function never follows links and never returns an error: failures are
/// counted in [`SweepReport::errors`].
pub fn sweep_stale_partials(dir: &Path, max_age: Duration) -> SweepReport {
    let mut report = SweepReport::default();
    let rd = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => {
            report.errors += 1;
            return report;
        }
    };
    for entry in rd {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => {
                report.errors += 1;
                continue;
            }
        };
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if !name_str.starts_with(PARTIAL_PREFIX) {
            continue;
        }
        let path = entry.path();
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(_) => {
                report.errors += 1;
                continue;
            }
        };
        if is_link_or_reparse(&meta) {
            report.skipped += 1;
            continue;
        }
        if meta.is_file() {
            if !is_stale(&path, max_age) {
                report.skipped += 1;
                continue;
            }
            match fs::remove_file(&path) {
                Ok(()) => report.removed_files += 1,
                Err(_) => report.errors += 1,
            }
        } else if meta.is_dir() {
            if !dir_has_owner_marker(&path) || !is_stale(&path, max_age) {
                report.skipped += 1;
                continue;
            }
            match fs::remove_dir_all(&path) {
                Ok(()) => report.removed_dirs += 1,
                Err(_) => report.errors += 1,
            }
        } else {
            report.skipped += 1;
        }
    }
    report
}

fn dir_has_owner_marker(dir: &Path) -> bool {
    let marker = dir.join(OWNER_MARKER);
    let meta = match fs::symlink_metadata(&marker) {
        Ok(m) => m,
        Err(_) => return false,
    };
    if !meta.is_file() || is_link_or_reparse(&meta) {
        return false;
    }
    match fs::read_to_string(&marker) {
        Ok(text) => text.lines().next().map(str::trim) == Some(OWNER_MARKER_MAGIC),
        Err(_) => false,
    }
}

#[cfg(windows)]
mod win {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };

    use super::*;

    pub(super) const REPLACE: u32 = MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH;

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain(Some(0)).collect()
    }

    pub(super) fn move_file_ex(src: &Path, dst: &Path, flags: u32) -> io::Result<()> {
        let src_w = wide(src);
        let dst_w = wide(dst);
        // SAFETY: both pointers are valid NUL-terminated UTF-16 buffers that
        // outlive the call.
        let ok = unsafe { MoveFileExW(src_w.as_ptr(), dst_w.as_ptr(), flags) };
        if ok != 0 {
            return Ok(());
        }
        let err = io::Error::last_os_error();
        map_error(err)
    }

    fn map_error(err: io::Error) -> io::Result<()> {
        // ERROR_FILE_EXISTS (80) and ERROR_ALREADY_EXISTS (183) both mean the
        // destination exists; surface them as ErrorKind::AlreadyExists.
        match err.raw_os_error() {
            Some(80) | Some(183) => Err(io::Error::new(io::ErrorKind::AlreadyExists, err)),
            _ => Err(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tuckvyn-platform-test-{tag}-{}-{}-{}",
            std::process::id(),
            PARTIAL_COUNTER.fetch_add(1, Ordering::Relaxed),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn replace_moves_over_existing() {
        let dir = temp_dir("replace");
        let src = dir.join("src");
        let dst = dir.join("dst");
        fs::write(&src, b"new").unwrap();
        fs::write(&dst, b"old").unwrap();
        atomic_rename_replace(&src, &dst).unwrap();
        assert!(!src.exists());
        assert_eq!(fs::read(&dst).unwrap(), b"new");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn replace_moves_to_new_path() {
        let dir = temp_dir("replace-new");
        let src = dir.join("src");
        let dst = dir.join("dst");
        fs::write(&src, b"data").unwrap();
        atomic_rename_replace(&src, &dst).unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"data");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn noreplace_refuses_existing_and_keeps_both() {
        let dir = temp_dir("noreplace");
        let src = dir.join("src");
        let dst = dir.join("dst");
        fs::write(&src, b"new").unwrap();
        fs::write(&dst, b"old").unwrap();
        let err = atomic_rename_noreplace(&src, &dst).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists, "error: {err:?}");
        assert_eq!(fs::read(&dst).unwrap(), b"old");
        assert_eq!(fs::read(&src).unwrap(), b"new");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn noreplace_moves_to_new_path() {
        let dir = temp_dir("noreplace-new");
        let src = dir.join("src");
        let dst = dir.join("dst");
        fs::write(&src, b"data").unwrap();
        atomic_rename_noreplace(&src, &dst).unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"data");
        assert!(!src.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn partial_paths_are_unique_and_prefixed() {
        let dir = temp_dir("partial");
        let a = unique_partial_path(&dir);
        let b = unique_partial_path(&dir);
        assert_ne!(a, b);
        assert!(
            a.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with(PARTIAL_PREFIX)
        );
        let (_p, f) = create_partial_file(&dir).unwrap();
        drop(f);
        let (_p2, f2) = create_partial_file(&dir).unwrap();
        drop(f2);
        let count = fs::read_dir(&dir)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_str()
                    .unwrap()
                    .starts_with(PARTIAL_PREFIX)
            })
            .count();
        assert_eq!(count, 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sweep_removes_only_stale_owned_artifacts() {
        let dir = temp_dir("sweep");
        let old_partial = dir.join(format!("{PARTIAL_PREFIX}old"));
        let young_partial = dir.join(format!("{PARTIAL_PREFIX}young"));
        let unrelated = dir.join("keep.txt");
        fs::write(&old_partial, b"x").unwrap();
        fs::write(&young_partial, b"x").unwrap();
        fs::write(&unrelated, b"x").unwrap();
        let old = SystemTime::now() - Duration::from_secs(3600);
        let f = OpenOptions::new().write(true).open(&old_partial).unwrap();
        f.set_modified(old).unwrap();
        drop(f);
        let f = OpenOptions::new().write(true).open(&unrelated).unwrap();
        f.set_modified(old).unwrap();
        drop(f);

        // abandoned directory without owner marker -> skipped
        let foreign_dir = dir.join(format!("{PARTIAL_PREFIX}foreign"));
        fs::create_dir(&foreign_dir).unwrap();
        fs::write(foreign_dir.join("junk"), b"x").unwrap();

        // owned directory with marker
        let owned_dir = dir.join(format!("{PARTIAL_PREFIX}owned"));
        fs::create_dir(&owned_dir).unwrap();
        fs::write(
            owned_dir.join(OWNER_MARKER),
            format!("{OWNER_MARKER_MAGIC}\npid=1\n"),
        )
        .unwrap();
        fs::write(owned_dir.join("payload"), b"x").unwrap();

        // young owner-marked dir must be skipped even with a normal max_age
        let young_owned = dir.join(format!("{PARTIAL_PREFIX}young-owned"));
        fs::create_dir(&young_owned).unwrap();
        fs::write(young_owned.join(OWNER_MARKER), OWNER_MARKER_MAGIC).unwrap();

        let report = sweep_stale_partials(&dir, Duration::from_secs(60));
        assert_eq!(report.removed_files, 1, "{report:?}");
        assert_eq!(report.errors, 0, "{report:?}");
        assert!(!old_partial.exists());
        assert!(young_partial.exists());
        assert!(unrelated.exists());
        assert!(foreign_dir.exists());
        assert!(young_owned.exists());
        // owned_dir was created moments ago, so it is not stale yet
        assert!(owned_dir.exists());

        // with zero age every owned entry is considered stale regardless of
        // filesystem timestamp granularity
        let report = sweep_stale_partials(&dir, Duration::ZERO);
        assert_eq!(report.removed_dirs, 2, "{report:?}");
        assert!(!owned_dir.exists());
        assert!(!young_owned.exists());
        assert!(foreign_dir.exists());
        assert!(unrelated.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
