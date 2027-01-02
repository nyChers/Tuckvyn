//! Headless application facade shared by the CLI and the desktop shell.
//!
//! Everything here is blocking and free of UI types: callers run a method on
//! a worker thread, pass a [CancelToken] for cancellation and receive
//! progress through a callback. Passwords are held in [SecretBytes] and are
//! never logged.
//!
//! ## Contract (v0.1.0-alpha)
//!
//! - list_archive: probe + enumerate entries (metadata only, no payload
//!   extraction). Stream-based formats (.gz, .bz2, .xz, .zst) report
//!   a single synthesized entry named after the archive stem.
//! - extract_archive: validate every entry name against the security rules,
//!   write into a private staging area and commit entry by entry. Path
//!   traversal, absolute paths, Windows device names, alternate data streams
//!   and links are rejected with warnings (never followed or written).
//! - create_archive: walk sources (files and directories, recursively;
//!   symlinks are skipped with a warning), write to a temp file next to the
//!   destination and atomically rename on success. Existing destination is
//!   replaced only when overwrite is true, otherwise E_CONFLICT.
//! - test_archive: read and verify every entry's checksum / authentication.
//!   Per-entry failures are collected into TestReport, not returned as Err.
//! - progress callbacks are advisory snapshots; phases are reported in
//!   order. Errors carry stable ErrorCodes from tuckvyn-core.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use tuckvyn_codec::{CodecCaps, CodecMode, CodecProvider};
use tuckvyn_core::{
    ArchiveError, CompressionLevel, CreateSpec, EncodingSummary, EntryId, EntryMeta,
    FormatCapabilities, FormatId, MethodChoice, NameEncoding, SecretBytes, WriteSummary,
};

use crate::registry::FormatRegistry;

/// Cooperative cancellation flag, cheap to clone.
#[derive(Clone, Debug, Default)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

/// Operation phase reported in [Progress].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Probing,
    Listing,
    Planning,
    Extracting,
    Reading,
    Writing,
    Verifying,
    Committing,
    Finalizing,
}

impl Phase {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Probing => "probing",
            Self::Listing => "listing",
            Self::Planning => "planning",
            Self::Extracting => "extracting",
            Self::Reading => "reading",
            Self::Writing => "writing",
            Self::Verifying => "verifying",
            Self::Committing => "committing",
            Self::Finalizing => "finalizing",
        }
    }
}

/// Advisory progress snapshot.
#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub phase: Option<Phase>,
    pub entries_done: u64,
    pub entries_total: Option<u64>,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    pub current: Option<String>,
}

/// What to do when an extracted entry's target already exists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConflictPolicy {
    /// Fail the entry (default); existing files are never overwritten.
    #[default]
    Fail,
    /// Replace existing files (atomic per-entry rename).
    Overwrite,
    /// Keep the existing file and write the new one as `name (2).ext`.
    Rename,
}

/// Subset of entries to extract.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ExtractEntries {
    #[default]
    All,
    Only(Vec<EntryId>),
}

/// Request to extract an archive.
#[derive(Clone, Debug)]
pub struct ExtractRequest {
    pub archive: PathBuf,
    pub destination: PathBuf,
    pub entries: ExtractEntries,
    pub conflict: ConflictPolicy,
    pub password: Option<SecretBytes>,
}

impl ExtractRequest {
    pub fn all(archive: impl Into<PathBuf>, destination: impl Into<PathBuf>) -> Self {
        Self {
            archive: archive.into(),
            destination: destination.into(),
            entries: ExtractEntries::All,
            conflict: ConflictPolicy::Fail,
            password: None,
        }
    }
}

/// Result of a successful extraction (individual rejected entries are
/// reported as warnings).
#[derive(Clone, Debug, Default)]
pub struct ExtractOutcome {
    pub entries_written: usize,
    pub bytes_written: u64,
    /// Rejected/failed entries and non-fatal notes, human readable.
    pub warnings: Vec<String>,
    /// Entries that could not be read or committed (already counted in
    /// `warnings`). The extraction itself still succeeded.
    pub entries_failed: usize,
    /// Entries rejected by the security policy before any write (unsafe
    /// names, links and special entries).
    pub entries_skipped: usize,
    /// Archive-level name-encoding summary of the decoded entry names.
    pub encoding: Option<EncodingSummary>,
}

/// Request to create an archive.
#[derive(Clone, Debug)]
pub struct CreateRequest {
    pub sources: Vec<PathBuf>,
    pub destination: PathBuf,
    pub format: FormatId,
    pub method: MethodChoice,
    pub level: CompressionLevel,
    /// When set (non-empty), the archive is encrypted with the format's
    /// default cipher (ZIP/7z: AES-256); formats without encryption reject it.
    pub password: Option<SecretBytes>,
    pub overwrite: bool,
}

impl CreateRequest {
    pub fn new(sources: Vec<PathBuf>, destination: impl Into<PathBuf>, format: FormatId) -> Self {
        Self {
            sources,
            destination: destination.into(),
            format,
            method: MethodChoice::Auto,
            level: CompressionLevel::Normal,
            password: None,
            overwrite: false,
        }
    }
}

/// One failed entry in a [TestReport].
#[derive(Clone, Debug)]
pub struct TestFailure {
    pub name: String,
    /// Stable error code (E_CORRUPT_*, E_WRONG_PASSWORD, ...).
    pub code: String,
    pub message: String,
}

/// Outcome of verifying one archive entry (F-08).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestStatus {
    /// A regular file whose checksum / authentication verified.
    Passed,
    /// The entry could not be verified (corrupt data, wrong password, I/O).
    Failed,
    /// Nothing to verify (directories and other non-file entries).
    Skipped,
    /// The format declares this entry in a way the build cannot verify.
    Unsupported,
}

impl TestStatus {
    /// Stable lowercase name used in JSON and text reports.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Skipped => "skipped",
            Self::Unsupported => "unsupported",
        }
    }
}

/// Per-entry result of archive verification (F-08).
#[derive(Clone, Debug)]
pub struct TestEntryResult {
    /// Entry id as listed by the archive.
    pub id: u64,
    /// Entry name exactly as stored in the archive.
    pub name: String,
    /// Compression method reported by the container, when known.
    pub method: Option<String>,
    /// Whether the entry is encrypted.
    pub encrypted: bool,
    /// Encryption scheme reported by the container, when known.
    pub encryption: Option<String>,
    /// Uncompressed size declared by the container, when known.
    pub size: Option<u64>,
    /// Verification status.
    pub status: TestStatus,
    /// Stable error code when `status` is `Failed` or `Unsupported`.
    pub error_code: Option<String>,
    /// Human-readable detail for non-passed entries.
    pub message: Option<String>,
}

/// Result of verifying an archive.
#[derive(Clone, Debug, Default)]
pub struct TestReport {
    pub ok: bool,
    pub entries_tested: usize,
    pub bytes_verified: u64,
    pub failures: Vec<TestFailure>,
    pub warnings: Vec<String>,
    /// One result per examined entry, in archive order (F-08).
    pub entries: Vec<TestEntryResult>,
    /// Number of entries with status `passed`.
    pub passed: usize,
    /// Number of entries with status `failed`.
    pub failed: usize,
    /// Number of entries with status `skipped`.
    pub skipped: usize,
    /// Number of entries with status `unsupported`.
    pub unsupported: usize,
    /// Archive-level name-encoding summary of the decoded entry names.
    pub encoding: Option<EncodingSummary>,
}

/// Result of a smart extraction (F-06): the chosen destination plus the outcome.
#[derive(Clone, Debug)]
pub struct SmartExtractOutcome {
    /// The planned destination, relative to the base directory.
    pub plan: crate::smart::SmartExtractPlan,
    /// Destination directory actually written to.
    pub destination: PathBuf,
    /// What the extraction pipeline wrote, skipped and failed.
    pub outcome: ExtractOutcome,
}

/// Headless service. Cheap to construct; the format registry is created
/// lazily on first use.
pub struct ArchiveService {
    registry: OnceLock<FormatRegistry>,
}

impl ArchiveService {
    pub fn new() -> Self {
        Self {
            registry: OnceLock::new(),
        }
    }

    /// The format registry, initialised on first access.
    pub fn registry(&self) -> &FormatRegistry {
        self.registry.get_or_init(FormatRegistry::new)
    }

    /// List archive entries. Stream formats return one synthesized entry.
    pub fn list_archive(
        &self,
        archive: &Path,
        password: Option<&SecretBytes>,
    ) -> Result<Vec<EntryMeta>, ArchiveError> {
        crate::engine::list_archive(self.registry(), archive, password)
    }

    /// List archive entries, optionally overriding the name encoding of
    /// entries that carry no encoding flag (`None` = automatic detection).
    pub fn list_archive_with_encoding(
        &self,
        archive: &Path,
        password: Option<&SecretBytes>,
        name_encoding: Option<NameEncoding>,
    ) -> Result<Vec<EntryMeta>, ArchiveError> {
        crate::engine::list_archive_with_encoding(self.registry(), archive, password, name_encoding)
    }

    /// Extract entries with the security pipeline.
    pub fn extract_archive(
        &self,
        request: &ExtractRequest,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&Progress),
    ) -> Result<ExtractOutcome, ArchiveError> {
        crate::engine::extract_archive(self.registry(), request, cancel, progress)
    }

    /// Extract with the smart destination rule (F-06): when every entry lives
    /// under one shared top-level directory the archive lands directly in
    /// `base_dir`; otherwise it lands in `base_dir/<sanitized archive stem>/`.
    /// `request.destination` is ignored; the chosen directory is returned in
    /// the outcome.
    pub fn extract_smart(
        &self,
        request: &ExtractRequest,
        base_dir: &Path,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&Progress),
    ) -> Result<SmartExtractOutcome, ArchiveError> {
        crate::engine::extract_smart(self.registry(), request, base_dir, cancel, progress)
    }

    /// Extract with the smart destination rule (F-06), optionally overriding
    /// the name encoding of entries that carry no encoding flag
    /// (`None` = automatic detection).
    pub fn extract_smart_with_encoding(
        &self,
        request: &ExtractRequest,
        base_dir: &Path,
        name_encoding: Option<NameEncoding>,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&Progress),
    ) -> Result<SmartExtractOutcome, ArchiveError> {
        crate::engine::extract_smart_with_encoding(
            self.registry(),
            request,
            base_dir,
            name_encoding,
            cancel,
            progress,
        )
    }

    /// Extract entries, optionally overriding the name encoding of entries
    /// that carry no encoding flag (`None` = automatic detection).
    pub fn extract_archive_with_encoding(
        &self,
        request: &ExtractRequest,
        name_encoding: Option<NameEncoding>,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&Progress),
    ) -> Result<ExtractOutcome, ArchiveError> {
        crate::engine::extract_archive_with_encoding(
            self.registry(),
            request,
            name_encoding,
            cancel,
            progress,
        )
    }

    /// Create an archive atomically.
    pub fn create_archive(
        &self,
        request: &CreateRequest,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&Progress),
    ) -> Result<WriteSummary, ArchiveError> {
        crate::engine::create_archive(self.registry(), request, cancel, progress)
    }

    /// Verify archive integrity and credentials.
    pub fn test_archive(
        &self,
        archive: &Path,
        password: Option<&SecretBytes>,
        progress: &mut dyn FnMut(&Progress),
    ) -> Result<TestReport, ArchiveError> {
        crate::engine::test_archive(self.registry(), archive, password, progress)
    }

    /// Verify archive integrity and credentials, reporting one result per
    /// entry and honouring `cancel` between entries and between chunks.
    /// Nothing is written to disk except the archive being read.
    pub fn test_archive_with_cancel(
        &self,
        archive: &Path,
        password: Option<&SecretBytes>,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&Progress),
    ) -> Result<TestReport, ArchiveError> {
        crate::engine::test_archive_with_cancel(
            self.registry(),
            archive,
            password,
            Some(cancel),
            progress,
        )
    }

    /// Verify archive integrity, optionally overriding the name encoding of
    /// entries that carry no encoding flag (`None` = automatic detection).
    pub fn test_archive_with_encoding(
        &self,
        archive: &Path,
        password: Option<&SecretBytes>,
        name_encoding: Option<NameEncoding>,
        progress: &mut dyn FnMut(&Progress),
    ) -> Result<TestReport, ArchiveError> {
        crate::engine::test_archive_with_encoding(
            self.registry(),
            archive,
            password,
            name_encoding,
            progress,
        )
    }

    /// Verify archive integrity with both a name-encoding override and
    /// cancellation, reporting one result per examined entry.
    pub fn test_archive_with_encoding_and_cancel(
        &self,
        archive: &Path,
        password: Option<&SecretBytes>,
        name_encoding: Option<NameEncoding>,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&Progress),
    ) -> Result<TestReport, ArchiveError> {
        crate::engine::test_archive_with_encoding_and_cancel(
            self.registry(),
            archive,
            password,
            name_encoding,
            Some(cancel),
            progress,
        )
    }

    /// Formats supported by this build with their capabilities.
    pub fn formats(&self) -> Vec<(FormatId, FormatCapabilities)> {
        crate::engine::formats(self.registry())
    }
}

impl Default for ArchiveService {
    fn default() -> Self {
        Self::new()
    }
}

/// The codec provider selected for this build (mode-hp or mode-rust).
pub fn codec_provider() -> Arc<dyn CodecProvider> {
    tuckvyn_codec_suite::provider()
}

/// Capability table of the selected provider; the single source of truth for
/// UI/CLI enablement.
pub fn codec_caps() -> CodecCaps {
    tuckvyn_codec_suite::caps()
}

/// Build variant (HighPerformance or PureRust).
pub fn codec_mode() -> CodecMode {
    tuckvyn_codec_suite::mode()
}

/// Build the CreateSpec described by request (used by tests and callers
/// that need the low-level spec).
pub fn create_spec_for(request: &CreateRequest) -> Result<CreateSpec, ArchiveError> {
    crate::engine::create_spec_for(request)
}
