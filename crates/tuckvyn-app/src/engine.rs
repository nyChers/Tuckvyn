//! Orchestration engine: list/extract/create/test on top of the format
//! registry, the codec provider and the security pipeline.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tuckvyn_codec::{CodecProvider, CreateCtx, OpenCtx};
use tuckvyn_core::{
    AddSource, AddSpec, ArchPath, ArchiveError, ArchiveReader, CreateSpec, DecodeHint,
    EncodingSummary, EncryptionKind, EncryptionSpec, EntryKind, EntryMeta, FormatCapabilities,
    FormatId, NameEncoding, SecretBytes, TestSink, WriteSummary,
};
use tuckvyn_platform as platform;
use tuckvyn_security::{
    ConflictPolicy as SecurityConflictPolicy, ExtractPolicy, ExtractProgress as SecProgress,
    ExtractSession,
};

use crate::registry::FormatRegistry;
use crate::service::{
    CancelToken, ConflictPolicy, CreateRequest, ExtractEntries, ExtractOutcome, ExtractRequest,
    Phase, Progress, SmartExtractOutcome, TestEntryResult, TestFailure, TestReport, TestStatus,
};

/// Default cipher used when a password is supplied for a new archive.
pub fn default_encryption_kind(format: FormatId) -> Option<EncryptionKind> {
    match format {
        FormatId::Zip | FormatId::SevenZ => Some(EncryptionKind::Aes256),
        _ => None,
    }
}

/// Translate a [CreateRequest] into the low-level [CreateSpec].
///
/// Rules: password non-empty => encryption enabled with the format default
/// cipher (AES-256 for ZIP and 7z); password on a format without encryption
/// => E_UNSUPPORTED_FEATURE; method Auto leaves method selection to the
/// format implementation.
pub fn create_spec_for(request: &CreateRequest) -> Result<CreateSpec, ArchiveError> {
    let mut spec = CreateSpec::new(request.format);
    spec.method = request.method;
    spec.level = request.level;
    let password = request.password.as_ref().filter(|p| !p.is_empty());
    if let Some(password) = password {
        let kind = default_encryption_kind(request.format).ok_or(
            ArchiveError::UnsupportedFeature("encryption is not supported for this format"),
        )?;
        spec.encrypt = Some(EncryptionSpec {
            kind,
            password: password.clone(),
        });
    }
    Ok(spec)
}

/// Open an archive, optionally overriding the name encoding of entries that
/// carry no encoding flag (`--encoding <label>`).
pub(crate) fn open_reader_with_encoding(
    registry: &FormatRegistry,
    archive: &Path,
    password: Option<&SecretBytes>,
    codec: Arc<dyn CodecProvider>,
    name_encoding: Option<NameEncoding>,
) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
    let ctx = OpenCtx {
        password: password.filter(|p| !p.is_empty()).cloned(),
        read_only: true,
        codec,
        decode_hint: name_encoding.map(|name_encoding| DecodeHint {
            name_encoding: Some(name_encoding),
        }),
    };
    registry.open(archive, &ctx)
}

/// List archive entries (metadata only).
pub fn list_archive(
    registry: &FormatRegistry,
    archive: &Path,
    password: Option<&SecretBytes>,
) -> Result<Vec<EntryMeta>, ArchiveError> {
    list_archive_with_encoding(registry, archive, password, None)
}

/// List archive entries, optionally overriding the name encoding of entries
/// that carry no encoding flag.
pub fn list_archive_with_encoding(
    registry: &FormatRegistry,
    archive: &Path,
    password: Option<&SecretBytes>,
    name_encoding: Option<NameEncoding>,
) -> Result<Vec<EntryMeta>, ArchiveError> {
    let codec = crate::service::codec_provider();
    let mut reader = open_reader_with_encoding(registry, archive, password, codec, name_encoding)?;
    let mut out = Vec::new();
    for item in reader.iter_entries() {
        out.push(item?);
    }
    Ok(out)
}

fn to_app_progress(p: &SecProgress) -> Progress {
    Progress {
        phase: Some(Phase::Extracting),
        entries_done: p.entries_done,
        entries_total: p.entries_total,
        bytes_done: p.bytes_done,
        bytes_total: p.bytes_total,
        current: p.current.clone(),
    }
}

fn is_fatal_open_error(error: &ArchiveError) -> bool {
    matches!(
        error,
        ArchiveError::PasswordRequired
            | ArchiveError::WrongPassword
            | ArchiveError::Cancelled
            | ArchiveError::Security(_)
            | ArchiveError::LimitExceeded(_)
    )
}

/// Extract archive entries through the security pipeline.
pub fn extract_archive(
    registry: &FormatRegistry,
    request: &ExtractRequest,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(&Progress),
) -> Result<ExtractOutcome, ArchiveError> {
    extract_archive_with_encoding(registry, request, None, cancel, progress)
}

/// Extract archive entries, optionally overriding the name encoding of
/// entries that carry no encoding flag.
pub fn extract_archive_with_encoding(
    registry: &FormatRegistry,
    request: &ExtractRequest,
    name_encoding: Option<NameEncoding>,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(&Progress),
) -> Result<ExtractOutcome, ArchiveError> {
    if cancel.is_cancelled() {
        return Err(ArchiveError::Cancelled);
    }
    progress(&Progress {
        phase: Some(Phase::Probing),
        ..Default::default()
    });

    let codec = crate::service::codec_provider();
    let mut reader = open_reader_with_encoding(
        registry,
        &request.archive,
        request.password.as_ref(),
        codec,
        name_encoding,
    )?;

    progress(&Progress {
        phase: Some(Phase::Listing),
        ..Default::default()
    });
    let mut entries: Vec<EntryMeta> = Vec::new();
    for item in reader.iter_entries() {
        entries.push(item?);
    }
    let total_entries = entries.len() as u64;
    progress(&Progress {
        phase: Some(Phase::Listing),
        entries_done: 0,
        entries_total: Some(total_entries),
        bytes_done: 0,
        bytes_total: None,
        current: None,
    });

    extract_listed(
        &mut *reader,
        &entries,
        request,
        &request.destination,
        cancel,
        progress,
    )
}

/// Extract with smart target selection (F-06).
///
/// The destination is planned from the archive's own listing: a shared
/// top-level directory extracts into `base_dir` itself (no duplicated `X/X/`
/// level), anything else into `base_dir/<sanitized archive stem>/`. Selection,
/// conflict policy, safety checks and progress phases are identical to
/// [`extract_archive`].
pub fn extract_smart(
    registry: &FormatRegistry,
    request: &ExtractRequest,
    base_dir: &Path,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(&Progress),
) -> Result<SmartExtractOutcome, ArchiveError> {
    extract_smart_with_encoding(registry, request, base_dir, None, cancel, progress)
}

/// Extract with smart target selection (F-06), optionally overriding the name
/// encoding of entries that carry no encoding flag (`None` = automatic).
pub fn extract_smart_with_encoding(
    registry: &FormatRegistry,
    request: &ExtractRequest,
    base_dir: &Path,
    name_encoding: Option<NameEncoding>,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(&Progress),
) -> Result<SmartExtractOutcome, ArchiveError> {
    if cancel.is_cancelled() {
        return Err(ArchiveError::Cancelled);
    }
    progress(&Progress {
        phase: Some(Phase::Probing),
        ..Default::default()
    });

    let codec = crate::service::codec_provider();
    let mut reader = open_reader_with_encoding(
        registry,
        &request.archive,
        request.password.as_ref(),
        codec,
        name_encoding,
    )?;

    progress(&Progress {
        phase: Some(Phase::Listing),
        ..Default::default()
    });
    let mut entries: Vec<EntryMeta> = Vec::new();
    for item in reader.iter_entries() {
        entries.push(item?);
    }
    let total_entries = entries.len() as u64;
    progress(&Progress {
        phase: Some(Phase::Listing),
        entries_done: 0,
        entries_total: Some(total_entries),
        bytes_done: 0,
        bytes_total: None,
        current: None,
    });

    let plan = crate::smart::plan_smart_extract(&request.archive, &entries);
    let destination = plan.target_dir(base_dir);
    let outcome = extract_listed(
        &mut *reader,
        &entries,
        request,
        &destination,
        cancel,
        progress,
    )?;
    Ok(SmartExtractOutcome {
        plan,
        destination,
        outcome,
    })
}

/// Shared extraction tail: select entries, run the security pipeline and
/// report the same progress phases for every entry point.
fn extract_listed(
    reader: &mut dyn ArchiveReader,
    entries: &[EntryMeta],
    request: &ExtractRequest,
    destination: &Path,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(&Progress),
) -> Result<ExtractOutcome, ArchiveError> {
    let selected: Vec<&EntryMeta> = match &request.entries {
        ExtractEntries::All => entries.iter().collect(),
        ExtractEntries::Only(ids) => {
            let wanted: HashSet<_> = ids.iter().copied().collect();
            entries.iter().filter(|m| wanted.contains(&m.id)).collect()
        }
    };
    let selected_total = selected.len() as u64;

    // Process regular files before directories/links so that a fatal payload
    // error (e.g. a missing or wrong password discovered on the first
    // encrypted entry) aborts the operation without leaving behind empty
    // directories that only existed as containers for failed entries. Stable
    // sort keeps the archive order within each group.
    let mut selected = selected;
    selected.sort_by_key(|m| !matches!(m.kind, EntryKind::File));

    progress(&Progress {
        phase: Some(Phase::Planning),
        entries_done: 0,
        entries_total: Some(selected_total),
        bytes_done: 0,
        bytes_total: None,
        current: None,
    });

    let policy = ExtractPolicy {
        conflict: match request.conflict {
            ConflictPolicy::Fail => SecurityConflictPolicy::Fail,
            ConflictPolicy::Overwrite => SecurityConflictPolicy::Overwrite,
            ConflictPolicy::Rename => SecurityConflictPolicy::Rename,
        },
        ..ExtractPolicy::default()
    };
    let mut session = ExtractSession::new(destination, policy)?;
    session.set_expected_entries(selected_total)?;

    let cancel_fn = || cancel.is_cancelled();
    for meta in &selected {
        if cancel.is_cancelled() {
            return Err(ArchiveError::Cancelled);
        }
        match &meta.kind {
            EntryKind::File => match reader.open_entry(meta.id) {
                Ok(mut stream) => {
                    let mut cb = |p: &SecProgress| progress(&to_app_progress(p));
                    session.extract_entry(meta, &mut *stream, &cancel_fn, &mut cb)?;
                }
                Err(e) if is_fatal_open_error(&e) => return Err(e),
                Err(e) => {
                    let mut cb = |p: &SecProgress| progress(&to_app_progress(p));
                    session.record_entry_error(meta, &e, &mut cb)?;
                }
            },
            _ => {
                let mut empty = io::empty();
                let mut cb = |p: &SecProgress| progress(&to_app_progress(p));
                session.extract_entry(meta, &mut empty, &cancel_fn, &mut cb)?;
            }
        }
    }

    let stats = session.into_stats();
    progress(&Progress {
        phase: Some(Phase::Finalizing),
        entries_done: (stats.entries_written + stats.entries_failed + stats.entries_skipped) as u64,
        entries_total: Some(selected_total),
        bytes_done: stats.bytes_written,
        bytes_total: None,
        current: None,
    });

    Ok(ExtractOutcome {
        entries_written: stats.entries_written,
        entries_failed: stats.entries_failed,
        entries_skipped: stats.entries_skipped,
        bytes_written: stats.bytes_written,
        warnings: stats.warnings,
        encoding: EncodingSummary::from_paths(entries.iter().map(|m| &m.path)),
    })
}

struct PlannedEntry {
    path: PathBuf,
    arcname: ArchPath,
    size: u64,
}

fn collect_source(
    path: &Path,
    arc_name: &str,
    dest_abs: &Path,
    out: &mut Vec<PlannedEntry>,
    warnings: &mut Vec<String>,
    cancel: &CancelToken,
) -> Result<(), ArchiveError> {
    if cancel.is_cancelled() {
        return Err(ArchiveError::Cancelled);
    }
    let meta = fs::symlink_metadata(path).map_err(ArchiveError::Io)?;
    if platform::is_link_or_reparse(&meta) {
        warnings.push(format!("skipped link or reparse point: {}", path.display()));
        return Ok(());
    }
    if let Ok(canonical) = fs::canonicalize(path)
        && canonical == dest_abs
    {
        // Never archive the output file itself (e.g. zip stored next to its inputs).
        return Ok(());
    }
    if meta.is_dir() {
        out.push(PlannedEntry {
            path: path.to_path_buf(),
            arcname: ArchPath::from_utf8(arc_name.to_string()),
            size: 0,
        });
        let mut children: Vec<PathBuf> = Vec::new();
        for entry in fs::read_dir(path).map_err(ArchiveError::Io)? {
            children.push(entry.map_err(ArchiveError::Io)?.path());
        }
        children.sort();
        for child in children {
            if cancel.is_cancelled() {
                return Err(ArchiveError::Cancelled);
            }
            let Some(name) = child.file_name().and_then(|n| n.to_str()) else {
                warnings.push(format!(
                    "skipped entry with a non-UTF-8 name: {}",
                    child.display()
                ));
                continue;
            };
            let child_arc = format!("{arc_name}/{name}");
            collect_source(&child, &child_arc, dest_abs, out, warnings, cancel)?;
        }
    } else if meta.is_file() {
        out.push(PlannedEntry {
            path: path.to_path_buf(),
            arcname: ArchPath::from_utf8(arc_name.to_string()),
            size: meta.len(),
        });
    } else {
        warnings.push(format!("skipped special entry: {}", path.display()));
    }
    Ok(())
}

fn map_commit_error(dest: &Path, error: io::Error, overwrite: bool) -> ArchiveError {
    match error.kind() {
        io::ErrorKind::AlreadyExists => {
            if overwrite {
                ArchiveError::Io(error)
            } else {
                ArchiveError::Conflict(format!("destination already exists: {}", dest.display()))
            }
        }
        io::ErrorKind::PermissionDenied => ArchiveError::PermissionDenied(format!(
            "cannot write destination {}: {error}",
            dest.display()
        )),
        _ => ArchiveError::Io(error),
    }
}

struct TempGuard {
    path: PathBuf,
    armed: bool,
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Create an archive: walk the sources, write to a private temp file next to
/// the destination and atomically move it into place on success.
pub fn create_archive(
    registry: &FormatRegistry,
    request: &CreateRequest,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(&Progress),
) -> Result<WriteSummary, ArchiveError> {
    if cancel.is_cancelled() {
        return Err(ArchiveError::Cancelled);
    }
    progress(&Progress {
        phase: Some(Phase::Probing),
        ..Default::default()
    });

    if request.sources.is_empty() {
        return Err(ArchiveError::Io(io::Error::new(
            io::ErrorKind::InvalidInput,
            "no input sources were given",
        )));
    }

    let file_name = request.destination.file_name().ok_or_else(|| {
        ArchiveError::Io(io::Error::new(
            io::ErrorKind::InvalidInput,
            "destination path has no file name",
        ))
    })?;
    let parent = match request.destination.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    fs::create_dir_all(&parent).map_err(ArchiveError::Io)?;
    let parent = fs::canonicalize(&parent).map_err(ArchiveError::Io)?;
    let dest = parent.join(file_name);

    match fs::symlink_metadata(&dest) {
        Ok(meta) => {
            if meta.is_dir() {
                return Err(ArchiveError::Conflict(format!(
                    "destination is an existing directory: {}",
                    dest.display()
                )));
            }
            if !request.overwrite {
                return Err(ArchiveError::Conflict(format!(
                    "destination already exists: {} (pass overwrite to replace it)",
                    dest.display()
                )));
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(ArchiveError::Io(e)),
    }

    let spec = create_spec_for(request)?;

    progress(&Progress {
        phase: Some(Phase::Planning),
        ..Default::default()
    });

    let mut planned: Vec<PlannedEntry> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    for source in &request.sources {
        let meta = fs::symlink_metadata(source).map_err(ArchiveError::Io)?;
        if platform::is_link_or_reparse(&meta) {
            warnings.push(format!(
                "skipped link or reparse point: {}",
                source.display()
            ));
            continue;
        }
        let canonical = fs::canonicalize(source).map_err(ArchiveError::Io)?;
        let Some(name) = canonical.file_name().and_then(|n| n.to_str()) else {
            return Err(ArchiveError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "source path has no usable file name",
            )));
        };
        collect_source(&canonical, name, &dest, &mut planned, &mut warnings, cancel)?;
    }
    if cancel.is_cancelled() {
        return Err(ArchiveError::Cancelled);
    }

    let total = planned.len() as u64;
    let total_bytes: u64 = planned.iter().map(|p| p.size).sum();
    progress(&Progress {
        phase: Some(Phase::Planning),
        entries_done: 0,
        entries_total: Some(total),
        bytes_done: 0,
        bytes_total: Some(total_bytes),
        current: None,
    });

    // Staging file in the destination directory, removed on any failure via
    // the guard below.
    let temp_path = platform::unique_partial_path(&parent);
    let mut guard = TempGuard {
        path: temp_path.clone(),
        armed: true,
    };

    let ctx = CreateCtx {
        temp_path: temp_path.clone(),
        codec: crate::service::codec_provider(),
    };
    let mut writer = registry.create(&dest, &spec, &ctx)?;

    progress(&Progress {
        phase: Some(Phase::Writing),
        entries_done: 0,
        entries_total: Some(total),
        bytes_done: 0,
        bytes_total: Some(total_bytes),
        current: None,
    });

    let mut done_bytes: u64 = 0;
    for (index, item) in planned.iter().enumerate() {
        if cancel.is_cancelled() {
            writer.abort();
            return Err(ArchiveError::Cancelled);
        }
        let src = AddSource {
            path: item.path.clone(),
            arcname: Some(item.arcname.clone()),
        };
        if let Err(e) = writer.add(src, AddSpec::default()) {
            writer.abort();
            return Err(e);
        }
        done_bytes = done_bytes.saturating_add(item.size);
        progress(&Progress {
            phase: Some(Phase::Writing),
            entries_done: (index + 1) as u64,
            entries_total: Some(total),
            bytes_done: done_bytes,
            bytes_total: Some(total_bytes),
            current: Some(item.arcname.display.clone()),
        });
    }
    if cancel.is_cancelled() {
        writer.abort();
        return Err(ArchiveError::Cancelled);
    }

    progress(&Progress {
        phase: Some(Phase::Finalizing),
        entries_done: total,
        entries_total: Some(total),
        bytes_done: done_bytes,
        bytes_total: Some(total_bytes),
        current: None,
    });
    let mut summary = writer.finish()?;
    if cancel.is_cancelled() {
        return Err(ArchiveError::Cancelled);
    }

    progress(&Progress {
        phase: Some(Phase::Committing),
        entries_done: total,
        entries_total: Some(total),
        bytes_done: summary.bytes_out,
        bytes_total: Some(summary.bytes_out),
        current: None,
    });
    let commit = if request.overwrite {
        platform::atomic_rename_replace(&temp_path, &dest)
    } else {
        platform::atomic_rename_noreplace(&temp_path, &dest)
    };
    if let Err(e) = commit {
        return Err(map_commit_error(&dest, e, request.overwrite));
    }
    guard.armed = false;
    let _ = platform::sync_dir(&parent);
    summary.warnings.extend(warnings);

    progress(&Progress {
        phase: Some(Phase::Committing),
        entries_done: total,
        entries_total: Some(total),
        bytes_done: summary.bytes_out,
        bytes_total: Some(summary.bytes_out),
        current: None,
    });
    Ok(summary)
}

fn classify_test_error(error: &ArchiveError) -> (String, String) {
    let code = match error {
        ArchiveError::Io(io)
            if matches!(
                io.kind(),
                io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
            ) =>
        {
            "E_CORRUPT_ARCHIVE".to_string()
        }
        other => other.code().as_str().to_string(),
    };
    (code, error.to_string())
}

struct ReportSink<'a> {
    entries_tested: usize,
    bytes_verified: u64,
    failures: Vec<TestFailure>,
    warnings: Vec<String>,
    entries: Vec<TestEntryResult>,
    entries_total: u64,
    cancel: Option<&'a CancelToken>,
    progress: &'a mut dyn FnMut(&Progress),
}

impl TestSink for ReportSink<'_> {
    fn is_cancelled(&self) -> bool {
        self.cancel.is_some_and(|token| token.is_cancelled())
    }

    fn on_entry_start(&mut self, meta: &EntryMeta) {
        (self.progress)(&Progress {
            phase: Some(Phase::Verifying),
            entries_done: self.entries_tested as u64,
            entries_total: Some(self.entries_total),
            bytes_done: self.bytes_verified,
            bytes_total: None,
            current: Some(meta.path.display.clone()),
        });
    }

    fn write(&mut self, data: &[u8]) {
        self.bytes_verified = self.bytes_verified.saturating_add(data.len() as u64);
    }

    fn on_entry_result(&mut self, meta: &EntryMeta, result: &Result<(), ArchiveError>) {
        self.entries_tested += 1;
        let base = TestEntryResult {
            id: meta.id.0,
            name: meta.path.display.clone(),
            method: meta.method.clone(),
            encrypted: meta.encrypted.is_some(),
            encryption: meta.encrypted.map(|kind| kind.name().to_string()),
            size: meta.size,
            status: TestStatus::Passed,
            error_code: None,
            message: None,
        };
        let entry = match result {
            Ok(()) => {
                if matches!(meta.kind, EntryKind::File) {
                    base
                } else {
                    TestEntryResult {
                        status: TestStatus::Skipped,
                        message: Some("not a regular file; nothing to verify".to_string()),
                        ..base
                    }
                }
            }
            Err(e) => {
                let (code, message) = classify_test_error(e);
                let unsupported = matches!(
                    e,
                    ArchiveError::UnsupportedFeature(_) | ArchiveError::UnsupportedFormat
                );
                self.failures.push(TestFailure {
                    name: meta.path.display.clone(),
                    code: code.clone(),
                    message: message.clone(),
                });
                TestEntryResult {
                    status: if unsupported {
                        TestStatus::Unsupported
                    } else {
                        TestStatus::Failed
                    },
                    error_code: Some(code),
                    message: Some(message),
                    ..base
                }
            }
        };
        self.entries.push(entry);
    }

    fn on_archive_result(&mut self, result: &Result<(), ArchiveError>) {
        if let Err(e) = result {
            let (code, message) = classify_test_error(e);
            self.failures.push(TestFailure {
                name: "<archive>".to_string(),
                code,
                message,
            });
        }
    }
}

/// Verify every entry's checksum / authentication.
pub fn test_archive(
    registry: &FormatRegistry,
    archive: &Path,
    password: Option<&SecretBytes>,
    progress: &mut dyn FnMut(&Progress),
) -> Result<TestReport, ArchiveError> {
    test_archive_with_cancel(registry, archive, password, None, progress)
}

/// Verify every entry's checksum / authentication, honouring an optional
/// cancellation token and returning one result per examined entry.
///
/// The test pass only reads the archive: nothing is written to disk. When
/// `cancel` fires, the pass stops as soon as possible and returns
/// [`ArchiveError::Cancelled`] instead of a partial report.
pub fn test_archive_with_cancel(
    registry: &FormatRegistry,
    archive: &Path,
    password: Option<&SecretBytes>,
    cancel: Option<&CancelToken>,
    progress: &mut dyn FnMut(&Progress),
) -> Result<TestReport, ArchiveError> {
    test_archive_with_encoding_and_cancel(
        registry,
        archive,
        password,
        None,
        cancel,
        progress,
    )
}

/// Verify every entry's checksum / authentication, optionally overriding the
/// name encoding of entries that carry no encoding flag.
pub fn test_archive_with_encoding(
    registry: &FormatRegistry,
    archive: &Path,
    password: Option<&SecretBytes>,
    name_encoding: Option<NameEncoding>,
    progress: &mut dyn FnMut(&Progress),
) -> Result<TestReport, ArchiveError> {
    test_archive_with_encoding_and_cancel(
        registry,
        archive,
        password,
        name_encoding,
        None,
        progress,
    )
}

/// Verify every entry's checksum / authentication with both an optional name
/// encoding override and an optional cancellation token.
#[allow(clippy::too_many_arguments)]
pub fn test_archive_with_encoding_and_cancel(
    registry: &FormatRegistry,
    archive: &Path,
    password: Option<&SecretBytes>,
    name_encoding: Option<NameEncoding>,
    cancel: Option<&CancelToken>,
    progress: &mut dyn FnMut(&Progress),
) -> Result<TestReport, ArchiveError> {
    if cancel.is_some_and(|token| token.is_cancelled()) {
        return Err(ArchiveError::Cancelled);
    }
    progress(&Progress {
        phase: Some(Phase::Probing),
        ..Default::default()
    });
    let codec = crate::service::codec_provider();
    let mut reader = open_reader_with_encoding(registry, archive, password, codec, name_encoding)?;
    let mut encoding: Option<EncodingSummary> = None;
    for item in reader.iter_entries() {
        let meta = item?;
        let summary = EncodingSummary::new(meta.path.encoding, meta.path.source);
        encoding = Some(match encoding {
            Some(current) => current.merge(summary),
            None => summary,
        });
    }
    let total = reader.len();
    progress(&Progress {
        phase: Some(Phase::Verifying),
        entries_done: 0,
        entries_total: Some(total),
        bytes_done: 0,
        bytes_total: None,
        current: None,
    });
    let mut sink = ReportSink {
        entries_tested: 0,
        bytes_verified: 0,
        failures: Vec::new(),
        warnings: Vec::new(),
        entries: Vec::new(),
        entries_total: total,
        cancel,
        progress,
    };
    let fatal = reader.test(&mut sink);
    let ReportSink {
        entries_tested,
        bytes_verified,
        failures,
        warnings,
        entries,
        entries_total: _,
        cancel: _,
        progress,
    } = sink;
    fatal?;
    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut skipped = 0usize;
    let mut unsupported = 0usize;
    for entry in &entries {
        match entry.status {
            TestStatus::Passed => passed += 1,
            TestStatus::Failed => failed += 1,
            TestStatus::Skipped => skipped += 1,
            TestStatus::Unsupported => unsupported += 1,
        }
    }
    progress(&Progress {
        phase: Some(Phase::Finalizing),
        entries_done: entries_tested as u64,
        entries_total: Some(total),
        bytes_done: bytes_verified,
        bytes_total: None,
        current: None,
    });
    Ok(TestReport {
        ok: failures.is_empty(),
        entries_tested,
        bytes_verified,
        failures,
        warnings,
        entries,
        passed,
        failed,
        skipped,
        unsupported,
        encoding,
    })
}

/// Formats supported by this build with their capabilities.
pub fn formats(registry: &FormatRegistry) -> Vec<(FormatId, FormatCapabilities)> {
    registry.formats()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tuckvyn_core::{CompressionLevel, EntryId, Method, MethodChoice};

    fn request(format: FormatId) -> CreateRequest {
        CreateRequest::new(vec![PathBuf::from("a.txt")], "out.bin", format)
    }

    #[test]
    fn spec_defaults_to_auto_method_and_normal_level() {
        let spec = create_spec_for(&request(FormatId::Zip)).unwrap();
        assert_eq!(spec.format, FormatId::Zip);
        assert_eq!(spec.method, MethodChoice::Auto);
        assert_eq!(spec.level, CompressionLevel::Normal);
        assert!(spec.encrypt.is_none());
        assert!(!spec.solid);
    }

    #[test]
    fn spec_propagates_method_and_level() {
        let mut req = request(FormatId::Tar);
        req.method = MethodChoice::Specific(Method::Deflate);
        req.level = CompressionLevel::Best;
        let spec = create_spec_for(&req).unwrap();
        assert_eq!(spec.format, FormatId::Tar);
        assert_eq!(spec.method, MethodChoice::Specific(Method::Deflate));
        assert_eq!(spec.level, CompressionLevel::Best);
        assert!(spec.encrypt.is_none());
    }

    #[test]
    fn zip_and_sevenz_password_enable_aes256() {
        for format in [FormatId::Zip, FormatId::SevenZ] {
            let mut req = request(format);
            req.password = Some(SecretBytes::from_password("s3cret-pass"));
            let spec = create_spec_for(&req).unwrap();
            let enc = spec.encrypt.as_ref().expect("encryption must be enabled");
            assert_eq!(enc.kind, EncryptionKind::Aes256, "format {format:?}");
            assert_eq!(enc.password.len(), "s3cret-pass".len());
            assert!(spec.method == MethodChoice::Auto);
        }
    }

    #[test]
    fn password_on_formats_without_encryption_is_rejected() {
        for format in [
            FormatId::Tar,
            FormatId::Gz,
            FormatId::Bz2,
            FormatId::Xz,
            FormatId::Zstd,
            FormatId::TarGz,
            FormatId::TarBz2,
            FormatId::TarXz,
            FormatId::TarZst,
            FormatId::Rar,
        ] {
            let mut req = request(format);
            req.password = Some(SecretBytes::from_password("s3cret-pass"));
            let err = create_spec_for(&req).unwrap_err();
            assert!(
                matches!(err, ArchiveError::UnsupportedFeature(_)),
                "format {format:?}: {err:?}"
            );
            assert_eq!(err.code().as_str(), "E_UNSUPPORTED_FEATURE");
            assert!(!err.to_string().contains("s3cret-pass"));
        }
    }

    #[test]
    fn empty_password_means_no_encryption() {
        let mut req = request(FormatId::Zip);
        req.password = Some(SecretBytes::from_password(""));
        let spec = create_spec_for(&req).unwrap();
        assert!(spec.encrypt.is_none());
        // and on a format without encryption an empty password is fine too
        let mut req = request(FormatId::Tar);
        req.password = Some(SecretBytes::from_password(""));
        assert!(create_spec_for(&req).unwrap().encrypt.is_none());
    }

    #[test]
    fn spec_debug_never_prints_the_password() {
        let mut req = request(FormatId::Zip);
        req.password = Some(SecretBytes::from_password("hunter2-very-secret"));
        let spec = create_spec_for(&req).unwrap();
        let debug = format!("{spec:?}");
        assert!(!debug.contains("hunter2-very-secret"), "{debug}");
        assert!(debug.contains("redacted"), "{debug}");
    }

    #[test]
    fn only_list_contains_known_entry_ids() {
        let ids = [EntryId(1), EntryId(3)];
        let wanted: HashSet<_> = ids.iter().copied().collect();
        let entries = [EntryId(1), EntryId(2), EntryId(3)];
        let selected: Vec<_> = entries.iter().filter(|id| wanted.contains(id)).collect();
        assert_eq!(selected, vec![&EntryId(1), &EntryId(3)]);
    }
}
