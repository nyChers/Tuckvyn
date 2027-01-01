//! Extraction pipeline: name validation, link policy, quotas, private staging
//! and conflict-safe atomic commit.
//!
//! The pipeline never writes archive bytes straight to the final target path:
//!
//! 1. the entry name is validated by [`crate::path`] and link/special entries
//!    are skipped with a warning;
//! 2. file payloads are streamed into a private staging file created in the
//!    destination root (`create_new`, sibling of the final target);
//! 3. the import is committed with an atomic rename; `Fail` refuses existing
//!    targets, `Overwrite` atomically replaces a non-directory, `Rename`
//!    chooses `name (2).ext`, `name (3).ext`, ...;
//! 4. any read error, quota violation, cancellation or commit failure discards
//!    the staging file, so a half-written final file can never be observed.
//!
//! Target path components are checked with `symlink_metadata` at every step;
//! links and Windows reparse points in the target are never followed or
//! overwritten.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use tuckvyn_core::{ArchiveError, EntryKind, EntryMeta, ErrorCode, SecurityError};
use tuckvyn_platform as platform;

use crate::path::{SafeRelPath, sanitize_entry_path_with_depth};

/// Default maximum number of entries processed by one extraction.
pub const DEFAULT_MAX_ENTRIES: u64 = 1_000_000;
/// Default maximum size of a single entry (64 GiB).
pub const DEFAULT_MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024 * 1024;
/// Default maximum total extracted bytes (500 GiB).
pub const DEFAULT_MAX_TOTAL_BYTES: u64 = 500 * 1024 * 1024 * 1024;
/// Default maximum path depth in components.
pub const DEFAULT_MAX_DEPTH: u32 = 16;
/// Size of the streaming read buffer.
pub const READ_CHUNK: usize = 64 * 1024;
/// Upper bound for conflict-renaming attempts on a single entry.
pub const MAX_RENAME_ATTEMPTS: u32 = 10_000;

/// What to do when the final target path already exists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConflictPolicy {
    /// Refuse the entry and record a failure; the existing target is kept.
    #[default]
    Fail,
    /// Atomically replace an existing regular file. Existing directories and
    /// links are never replaced.
    Overwrite,
    /// Keep the existing target and write to `name (2).ext`, `name (3).ext`, ...
    Rename,
}

impl ConflictPolicy {
    /// Stable lower-case name used by the CLI and reports.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Fail => "fail",
            Self::Overwrite => "overwrite",
            Self::Rename => "rename",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "fail" => Some(Self::Fail),
            "overwrite" => Some(Self::Overwrite),
            "rename" => Some(Self::Rename),
            _ => None,
        }
    }
}

/// Limits and behaviour of one extraction.
#[derive(Clone, Debug)]
pub struct ExtractPolicy {
    /// Maximum number of entries processed (counted, written, skipped or failed).
    pub max_entries: u64,
    /// Maximum bytes for one entry.
    pub max_entry_bytes: u64,
    /// Maximum total bytes of committed entries.
    pub max_total_bytes: u64,
    /// Maximum number of path components.
    pub max_depth: u32,
    /// Existing-target behaviour.
    pub conflict: ConflictPolicy,
    /// Preserve entry modification times (best effort).
    pub preserve_mtime: bool,
}

impl Default for ExtractPolicy {
    fn default() -> Self {
        Self {
            max_entries: DEFAULT_MAX_ENTRIES,
            max_entry_bytes: DEFAULT_MAX_ENTRY_BYTES,
            max_total_bytes: DEFAULT_MAX_TOTAL_BYTES,
            max_depth: DEFAULT_MAX_DEPTH,
            conflict: ConflictPolicy::Fail,
            preserve_mtime: true,
        }
    }
}

impl ExtractPolicy {
    pub fn with_conflict(mut self, conflict: ConflictPolicy) -> Self {
        self.conflict = conflict;
        self
    }
}

/// Snapshot passed to the progress callback.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExtractProgress {
    pub entries_total: Option<u64>,
    /// Entries finished so far (written + failed + skipped).
    pub entries_done: u64,
    /// Committed bytes plus bytes staged for the entry in progress.
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    pub current: Option<String>,
}

/// A single entry-level failure, with archive-neutral error code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryFailure {
    /// Printable (control-character escaped) entry name.
    pub name: String,
    pub code: ErrorCode,
    pub message: String,
}

/// Aggregated result of extracting entries through one session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExtractStats {
    pub entries_written: usize,
    pub entries_failed: usize,
    pub entries_skipped: usize,
    pub bytes_written: u64,
    pub warnings: Vec<String>,
    pub failures: Vec<EntryFailure>,
}

/// Per-entry outcome returned by [`ExtractSession::extract_entry`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryStatus {
    /// Committed to its final path (`bytes` = payload size, directories 0).
    Written(u64),
    /// Rejected or skipped because of the security policy; see warnings.
    Skipped,
    /// Could not be read or committed; nothing was left at the final path.
    Failed,
}

struct PartialGuard {
    path: PathBuf,
    armed: bool,
}

impl PartialGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for PartialGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// The extraction state for one destination directory.
///
/// Create one session per extraction, feed it entries from the archive reader
/// in order, and finish with [`ExtractSession::into_stats`].
pub struct ExtractSession {
    root: PathBuf,
    policy: ExtractPolicy,
    entries_seen: u64,
    expected_entries: Option<u64>,
    stats: ExtractStats,
}

impl ExtractSession {
    /// Prepare `destination` (created if needed) and return a session rooted at
    /// its canonical path.
    pub fn new(destination: &Path, policy: ExtractPolicy) -> Result<Self, ArchiveError> {
        fs::create_dir_all(destination)?;
        let root = fs::canonicalize(destination)?;
        let meta = fs::metadata(&root)?;
        if !meta.is_dir() {
            return Err(ArchiveError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "extraction destination is not a directory",
            )));
        }
        Ok(Self {
            root,
            policy,
            entries_seen: 0,
            expected_entries: None,
            stats: ExtractStats::default(),
        })
    }

    /// Canonical destination root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn policy(&self) -> &ExtractPolicy {
        &self.policy
    }

    pub fn stats(&self) -> &ExtractStats {
        &self.stats
    }

    pub fn into_stats(self) -> ExtractStats {
        self.stats
    }

    /// Declare the total entry count up front so it can be shown in progress
    /// and checked against the entry quota before any work starts.
    pub fn set_expected_entries(&mut self, total: u64) -> Result<(), ArchiveError> {
        if total > self.policy.max_entries {
            return Err(ArchiveError::Security(SecurityError::TooManyEntries));
        }
        self.expected_entries = Some(total);
        Ok(())
    }

    fn completed_entries(&self) -> u64 {
        (self.stats.entries_written + self.stats.entries_failed + self.stats.entries_skipped) as u64
    }

    fn snapshot(&self, current: &str, live_bytes: u64) -> ExtractProgress {
        ExtractProgress {
            entries_total: self.expected_entries,
            entries_done: self.completed_entries(),
            bytes_done: self.stats.bytes_written.saturating_add(live_bytes),
            bytes_total: None,
            current: Some(current.to_string()),
        }
    }

    fn emit(&self, progress: &mut dyn FnMut(&ExtractProgress), current: &str, live_bytes: u64) {
        progress(&self.snapshot(current, live_bytes));
    }

    fn begin_entry(&mut self) -> Result<(), ArchiveError> {
        self.entries_seen = self.entries_seen.saturating_add(1);
        if self.entries_seen > self.policy.max_entries {
            return Err(ArchiveError::Security(SecurityError::TooManyEntries));
        }
        Ok(())
    }

    fn record_failure(&mut self, safe_name: &str, code: ErrorCode, message: &str) {
        self.stats.entries_failed += 1;
        self.stats.failures.push(EntryFailure {
            name: safe_name.to_string(),
            code,
            message: message.to_string(),
        });
        self.stats
            .warnings
            .push(format!("failed entry '{safe_name}' ({code}): {message}"));
    }

    fn record_io_failure(&mut self, safe_name: &str, error: &io::Error) {
        let code = if error.kind() == io::ErrorKind::PermissionDenied {
            ErrorCode::IO_PERMISSION
        } else {
            ErrorCode::IO
        };
        self.record_failure(safe_name, code, &error.to_string());
    }

    fn record_skip(&mut self, safe_name: &str, code: ErrorCode, message: &str) {
        self.stats.entries_skipped += 1;
        self.stats
            .warnings
            .push(format!("skipped entry '{safe_name}' ({code}): {message}"));
    }

    /// Record an entry-level failure discovered before streaming started (for
    /// example when the format layer could not open the entry). Counts against
    /// the entry quota like [`Self::extract_entry`].
    pub fn record_entry_error(
        &mut self,
        meta: &EntryMeta,
        error: &ArchiveError,
        progress: &mut dyn FnMut(&ExtractProgress),
    ) -> Result<(), ArchiveError> {
        self.begin_entry()?;
        let safe_name = printable_name(&meta.path.display);
        let code = error.code();
        let message = format!("could not open entry: {error}");
        self.record_failure(&safe_name, code, &message);
        self.emit(progress, &safe_name, 0);
        Ok(())
    }

    /// Extract a single entry.
    ///
    /// Task-level errors (`Err`) abort the extraction: cancellation, quota
    /// violations (`TooManyEntries`, `QuotaEntry`, `QuotaTotal`), or local
    /// write failures such as a full disk while staging. Entry-level problems
    /// (unsafe name, link entry, read/CRC failure from `reader`, conflicts,
    /// target-path problems) are recorded in the stats and reported as
    /// `Ok(EntryStatus::Skipped | EntryStatus::Failed)`; no final file is left
    /// behind for those entries.
    pub fn extract_entry(
        &mut self,
        meta: &EntryMeta,
        reader: &mut dyn Read,
        cancel: &dyn Fn() -> bool,
        progress: &mut dyn FnMut(&ExtractProgress),
    ) -> Result<EntryStatus, ArchiveError> {
        if cancel() {
            return Err(ArchiveError::Cancelled);
        }
        self.begin_entry()?;
        let raw_name = &meta.path.display;
        let safe_name = printable_name(raw_name);
        self.emit(progress, &safe_name, 0);

        let is_file = matches!(meta.kind, EntryKind::File);
        let is_dir = matches!(meta.kind, EntryKind::Dir);
        if !is_file && !is_dir {
            let label = match &meta.kind {
                EntryKind::Symlink { .. } => "symbolic link",
                EntryKind::Hardlink { .. } => "hard link",
                _ => "special entry",
            };
            let err = SecurityError::LinkNotAllowed;
            self.record_skip(
                &safe_name,
                err.code(),
                &format!("links and special entries are not extracted ({label})"),
            );
            self.emit(progress, &safe_name, 0);
            return Ok(EntryStatus::Skipped);
        }

        let rel = match sanitize_entry_path_with_depth(raw_name, self.policy.max_depth) {
            Ok(rel) => rel,
            Err(err) => {
                self.record_skip(
                    &safe_name,
                    err.code(),
                    &format!("rejected entry name: {err}"),
                );
                self.emit(progress, &safe_name, 0);
                return Ok(EntryStatus::Skipped);
            }
        };

        if is_dir {
            let ok = self.create_dir_entry(&rel, &safe_name);
            self.emit(progress, &safe_name, 0);
            return Ok(if ok {
                self.stats.entries_written += 1;
                EntryStatus::Written(0)
            } else {
                EntryStatus::Failed
            });
        }

        // ---- regular file: stage, verify by reading to EOF, then commit ----
        let (temp_path, mut file) = match platform::create_partial_file(&self.root) {
            Ok(pair) => pair,
            Err(e) => return Err(ArchiveError::Io(e)),
        };
        let mut guard = PartialGuard::new(temp_path.clone());
        let mut buf = vec![0u8; READ_CHUNK];
        let mut entry_bytes: u64 = 0;

        loop {
            if cancel() {
                return Err(ArchiveError::Cancelled);
            }
            let n = match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    // A stream may surface a structured ArchiveError as the
                    // inner payload (e.g. 7z reports a missing/wrong password
                    // only when the encrypted payload is first read). Password
                    // failures are fatal for the whole operation, not per-entry.
                    if let Some(inner) = e
                        .get_ref()
                        .and_then(|source| source.downcast_ref::<ArchiveError>())
                    {
                        match inner {
                            ArchiveError::PasswordRequired => {
                                return Err(ArchiveError::PasswordRequired);
                            }
                            ArchiveError::WrongPassword => {
                                return Err(ArchiveError::WrongPassword);
                            }
                            _ => {}
                        }
                    }
                    // Read/CRC failure reported by the entry stream: discard the
                    // staging file and record the entry as failed.
                    self.record_failure(
                        &safe_name,
                        ErrorCode::CORRUPT_ARCHIVE,
                        &format!("failed to read entry payload: {e}"),
                    );
                    self.emit(progress, &safe_name, 0);
                    return Ok(EntryStatus::Failed);
                }
            };
            entry_bytes = entry_bytes.saturating_add(n as u64);
            if entry_bytes > self.policy.max_entry_bytes {
                return Err(ArchiveError::Security(SecurityError::QuotaEntry));
            }
            if self.stats.bytes_written.saturating_add(entry_bytes) > self.policy.max_total_bytes {
                return Err(ArchiveError::Security(SecurityError::QuotaTotal));
            }
            if let Err(e) = file.write_all(&buf[..n]) {
                return Err(ArchiveError::Io(e));
            }
            self.emit(progress, &safe_name, entry_bytes);
        }

        if cancel() {
            return Err(ArchiveError::Cancelled);
        }

        if self.policy.preserve_mtime {
            if let Some(ts) = meta.mtime {
                if let Err(e) = file.set_modified(ts.to_system_time()) {
                    self.stats.warnings.push(format!(
                        "could not preserve modification time for '{safe_name}': {e}"
                    ));
                }
            }
        }
        if let Err(e) = file.flush() {
            return Err(ArchiveError::Io(e));
        }
        // Close the handle before the rename (Windows will not move an open
        // file that lacks delete sharing).
        drop(file);

        if !self.commit_file(&rel, &temp_path, &safe_name) {
            self.emit(progress, &safe_name, 0);
            return Ok(EntryStatus::Failed);
        }
        guard.disarm();
        self.stats.entries_written += 1;
        self.stats.bytes_written = self.stats.bytes_written.saturating_add(entry_bytes);
        self.emit(progress, &safe_name, 0);
        Ok(EntryStatus::Written(entry_bytes))
    }

    /// Create the directory chain for `comps` under the root, refusing to
    /// traverse any existing link or reparse point.
    fn ensure_dirs(&self, comps: &[String]) -> Result<PathBuf, DirError> {
        let mut cur = self.root.clone();
        for (index, comp) in comps.iter().enumerate() {
            cur.push(comp);
            match dir_step(&cur) {
                Ok(DirStep::ExistsDir) | Ok(DirStep::Created) => {}
                Ok(DirStep::LinkOrReparse) => return Err(DirError::Link { index }),
                Ok(DirStep::NotDir) => return Err(DirError::NotDir { index }),
                Err(e) => return Err(DirError::Io(e)),
            }
        }
        Ok(cur)
    }

    fn create_dir_entry(&mut self, rel: &SafeRelPath, safe_name: &str) -> bool {
        let parent_comps = rel.parent_components();
        let parent_path = match self.ensure_dirs(parent_comps) {
            Ok(p) => p,
            Err(DirError::Link { .. }) => {
                self.record_failure(
                    safe_name,
                    SecurityError::LinkInTarget.code(),
                    "target path contains a link or reparse point",
                );
                return false;
            }
            Err(DirError::NotDir { .. }) => {
                self.record_failure(
                    safe_name,
                    ErrorCode::CONFLICT,
                    "a parent path component exists and is not a directory",
                );
                return false;
            }
            Err(DirError::Io(e)) => {
                self.record_io_failure(safe_name, &e);
                return false;
            }
        };
        let original = rel.file_name().unwrap_or_default();
        let mut n: u32 = 1;
        loop {
            if n > MAX_RENAME_ATTEMPTS {
                self.record_failure(
                    safe_name,
                    ErrorCode::CONFLICT,
                    "could not find a free name for the directory",
                );
                return false;
            }
            let cand_name = rename_candidate_name(original, n);
            let cand_path = parent_path.join(&cand_name);
            let occupied = match fs::symlink_metadata(&cand_path) {
                Ok(m) => {
                    if platform::is_link_or_reparse(&m) {
                        if n == 1 {
                            self.record_failure(
                                safe_name,
                                SecurityError::LinkInTarget.code(),
                                "target path contains a link or reparse point",
                            );
                            return false;
                        }
                        // occupied by a link; never follow, just try the next name
                        n += 1;
                        continue;
                    }
                    if m.is_dir() {
                        match self.policy.conflict {
                            ConflictPolicy::Fail | ConflictPolicy::Overwrite => {
                                // Merge into the existing directory; children are
                                // validated individually.
                                return true;
                            }
                            ConflictPolicy::Rename => {
                                n += 1;
                                continue;
                            }
                        }
                    }
                    // Existing non-directory at the target path.
                    match self.policy.conflict {
                        ConflictPolicy::Fail => {
                            self.record_failure(
                                safe_name,
                                ErrorCode::CONFLICT,
                                "target already exists and is not a directory",
                            );
                            return false;
                        }
                        ConflictPolicy::Overwrite => {
                            self.record_failure(
                                safe_name,
                                ErrorCode::CONFLICT,
                                "cannot replace an existing file with a directory",
                            );
                            return false;
                        }
                        ConflictPolicy::Rename => {
                            n += 1;
                            continue;
                        }
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => false,
                Err(e) => {
                    self.record_io_failure(safe_name, &e);
                    return false;
                }
            };
            let _ = occupied;
            match fs::create_dir(&cand_path) {
                Ok(()) => return true,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    n += 1;
                    continue;
                }
                Err(e) => {
                    self.record_io_failure(safe_name, &e);
                    return false;
                }
            }
        }
    }

    /// Commit a fully staged file to its final path according to the conflict
    /// policy. Returns `true` when `temp` was moved into place.
    fn commit_file(&mut self, rel: &SafeRelPath, temp: &Path, safe_name: &str) -> bool {
        let parent_path = match self.ensure_dirs(rel.parent_components()) {
            Ok(p) => p,
            Err(DirError::Link { .. }) => {
                self.record_failure(
                    safe_name,
                    SecurityError::LinkInTarget.code(),
                    "target path contains a link or reparse point",
                );
                return false;
            }
            Err(DirError::NotDir { .. }) => {
                self.record_failure(
                    safe_name,
                    ErrorCode::CONFLICT,
                    "a parent path component exists and is not a directory",
                );
                return false;
            }
            Err(DirError::Io(e)) => {
                self.record_io_failure(safe_name, &e);
                return false;
            }
        };
        let original = rel.file_name().unwrap_or_default();
        let mut n: u32 = 1;
        loop {
            if n > MAX_RENAME_ATTEMPTS {
                self.record_failure(
                    safe_name,
                    ErrorCode::CONFLICT,
                    "could not find a free name for the entry",
                );
                return false;
            }
            let cand_name = rename_candidate_name(original, n);
            let cand_path = parent_path.join(&cand_name);
            match fs::symlink_metadata(&cand_path) {
                Ok(m) => {
                    if platform::is_link_or_reparse(&m) {
                        if n == 1 {
                            self.record_failure(
                                safe_name,
                                SecurityError::LinkInTarget.code(),
                                "target path contains a link or reparse point",
                            );
                            return false;
                        }
                        n += 1;
                        continue;
                    }
                    if m.is_dir() {
                        match self.policy.conflict {
                            ConflictPolicy::Rename => {
                                n += 1;
                                continue;
                            }
                            ConflictPolicy::Fail => {
                                self.record_failure(
                                    safe_name,
                                    ErrorCode::CONFLICT,
                                    "target already exists (directory)",
                                );
                                return false;
                            }
                            ConflictPolicy::Overwrite => {
                                self.record_failure(
                                    safe_name,
                                    ErrorCode::CONFLICT,
                                    "cannot replace an existing directory with a file",
                                );
                                return false;
                            }
                        }
                    }
                    // Existing regular file.
                    match self.policy.conflict {
                        ConflictPolicy::Fail => {
                            self.record_failure(
                                safe_name,
                                ErrorCode::CONFLICT,
                                &format!("target already exists: {rel}"),
                            );
                            return false;
                        }
                        ConflictPolicy::Overwrite => {
                            return match platform::atomic_rename_replace(temp, &cand_path) {
                                Ok(()) => {
                                    let _ = platform::sync_dir(&parent_path);
                                    true
                                }
                                Err(e) => {
                                    self.record_io_failure(safe_name, &e);
                                    false
                                }
                            };
                        }
                        ConflictPolicy::Rename => {
                            n += 1;
                            continue;
                        }
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    match platform::atomic_rename_noreplace(temp, &cand_path) {
                        Ok(()) => {
                            let _ = platform::sync_dir(&parent_path);
                            return true;
                        }
                        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                            match self.policy.conflict {
                                ConflictPolicy::Fail => {
                                    self.record_failure(
                                        safe_name,
                                        ErrorCode::CONFLICT,
                                        &format!("target already exists: {rel}"),
                                    );
                                    return false;
                                }
                                ConflictPolicy::Overwrite => {
                                    return match platform::atomic_rename_replace(temp, &cand_path) {
                                        Ok(()) => {
                                            let _ = platform::sync_dir(&parent_path);
                                            true
                                        }
                                        Err(e) => {
                                            self.record_io_failure(safe_name, &e);
                                            false
                                        }
                                    };
                                }
                                ConflictPolicy::Rename => {
                                    n += 1;
                                    continue;
                                }
                            }
                        }
                        Err(e) => {
                            self.record_io_failure(safe_name, &e);
                            return false;
                        }
                    }
                }
                Err(e) => {
                    self.record_io_failure(safe_name, &e);
                    return false;
                }
            }
        }
    }
}

enum DirStep {
    ExistsDir,
    Created,
    LinkOrReparse,
    NotDir,
}

fn dir_step(cur: &Path) -> io::Result<DirStep> {
    match fs::symlink_metadata(cur) {
        Ok(m) => Ok(classify_existing(&m)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => match fs::create_dir(cur) {
            Ok(()) => Ok(DirStep::Created),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                let m = fs::symlink_metadata(cur)?;
                Ok(classify_existing(&m))
            }
            Err(e) => Err(e),
        },
        Err(e) => Err(e),
    }
}

fn classify_existing(meta: &fs::Metadata) -> DirStep {
    if platform::is_link_or_reparse(meta) {
        DirStep::LinkOrReparse
    } else if meta.is_dir() {
        DirStep::ExistsDir
    } else {
        DirStep::NotDir
    }
}

enum DirError {
    Link {
        #[allow(dead_code)]
        index: usize,
    },
    NotDir {
        #[allow(dead_code)]
        index: usize,
    },
    Io(io::Error),
}

/// `name (2).ext`, `name (3).ext`, ... for conflict renaming. `index <= 1`
/// returns the original name. Leading dots are part of the stem, so
/// `.bashrc` becomes `.bashrc (2)` and `archive.tar.gz` becomes
/// `archive.tar (2).gz`.
pub fn rename_candidate_name(name: &str, index: u32) -> String {
    if index <= 1 {
        return name.to_string();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(pos) if pos > 0 && pos + 1 < name.len() => (&name[..pos], &name[pos..]),
        _ => (name, ""),
    };
    format!("{stem} ({index}){ext}")
}

/// Escape control characters for inclusion in warnings/messages. Printable
/// characters (including non-ASCII names) are kept as-is.
pub fn printable_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_control() {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_names() {
        assert_eq!(rename_candidate_name("a.txt", 1), "a.txt");
        assert_eq!(rename_candidate_name("a.txt", 2), "a (2).txt");
        assert_eq!(
            rename_candidate_name("archive.tar.gz", 3),
            "archive.tar (3).gz"
        );
        assert_eq!(rename_candidate_name(".bashrc", 2), ".bashrc (2)");
        assert_eq!(rename_candidate_name("README", 2), "README (2)");
        assert_eq!(rename_candidate_name("file.", 2), "file. (2)");
    }

    #[test]
    fn conflict_policy_names_roundtrip() {
        for p in [
            ConflictPolicy::Fail,
            ConflictPolicy::Overwrite,
            ConflictPolicy::Rename,
        ] {
            assert_eq!(ConflictPolicy::from_name(p.name()), Some(p));
        }
        assert_eq!(ConflictPolicy::from_name("nope"), None);
        assert_eq!(ConflictPolicy::default(), ConflictPolicy::Fail);
    }

    #[test]
    fn printable_names_escape_controls_only() {
        assert_eq!(printable_name("a\nb"), "a\\nb");
        assert_eq!(printable_name("a\0b"), "a\\u{0}b");
        assert_eq!(printable_name("中文.txt"), "中文.txt");
    }
}
