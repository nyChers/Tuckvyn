//! Archives as folders: a lazy, read-only in-archive VFS.
//!
//! An archive is surfaced as an immutable flat table of normalized POSIX-style
//! paths. Directory entries missing from the archive are synthesized from the
//! paths of the entries below them, the table is sorted (directories first) so
//! listings are stable, and every lookup goes through [normalize_path], which
//! makes `a//b/`, `/a/b` and `a/b` the same node.
//!
//! Nothing is decompressed at open time: [ArchiveSession::read_entry] and the
//! `extract_*` methods open the underlying format stream on demand, so browsing
//! a huge archive only costs the central-directory / header scan. Extraction is
//! delegated to the existing security pipeline ([tuckvyn_security]), which owns
//! path validation, quotas, staging and atomic commit.
//!
//! See `docs/design/adr-archive-browsing.md` for the virtual path rules and the
//! memory / streaming boundaries.

use std::collections::{BTreeMap, HashSet};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use tuckvyn_core::{
    ArchPath, ArchiveError, ArchiveReader, EncodingSummary, EntryId, EntryKind, EntryMeta,
    FormatId, NameEncoding, SecretBytes, SecurityError,
};
use tuckvyn_security::{
    DEFAULT_MAX_DEPTH, EntryStatus, ExtractPolicy, ExtractProgress, ExtractSession, ExtractStats,
    sanitize_entry_path_with_depth,
};

use crate::engine;
use crate::registry::FormatRegistry;
use crate::service::{CancelToken, ConflictPolicy, ExtractEntries, ExtractRequest, Progress};

/// Hard ceiling for [ArchiveSession::read_entry], regardless of the caller's
/// limit. Entries above it stay browsable and extractable (streaming to disk),
/// but are never buffered in memory in one piece.
pub const MAX_READ_ENTRY_BYTES: u64 = 256 * 1024 * 1024;

/// Chunk size used for the streaming reads of `read_entry` and the password probe.
const READ_CHUNK: usize = 64 * 1024;

/// Entries at or below this declared size are used to validate the password at
/// open time; larger entries are validated lazily on first read.
const PASSWORD_PROBE_LIMIT: u64 = 64 * 1024;

/// One entry of the in-archive view, as returned by [ArchiveSession::entries]
/// and [ArchiveSession::list_dir].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveEntry {
    /// Normalized path inside the archive (`docs/readme.txt`). Never absolute,
    /// never `.` / `..`, never empty for a visible node.
    pub path: String,
    /// True for explicit and synthesized directory nodes.
    pub is_dir: bool,
    /// Declared uncompressed size, when the container knows it.
    pub size: Option<u64>,
    /// Declared compressed (packed) size, when the container knows it.
    pub packed_size: Option<u64>,
    /// Modification time in seconds since the Unix epoch, when available.
    pub modified: Option<i64>,
    /// True when the entry payload is encrypted.
    pub encrypted: bool,
}

impl ArchiveEntry {
    /// The final path component of this entry.
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    /// Parent directory path (`""` for nodes at the archive root).
    pub fn parent(&self) -> &str {
        parent_dir(&self.path).unwrap_or("")
    }
}

/// Result of [ArchiveSession::extract_all].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExtractSummary {
    /// Files and directories committed to the destination.
    pub entries_written: usize,
    /// Entries rejected or unreadable; nothing was left at their final path.
    pub entries_failed: usize,
    /// Entries rejected by the security policy before touching the disk.
    pub entries_skipped: usize,
    /// Payload bytes written.
    pub bytes_written: u64,
    /// Human-readable warnings (one per skipped or failed entry at most).
    pub warnings: Vec<String>,
}

struct VfsNode {
    entry: ArchiveEntry,
    /// Metadata of the real archive entry behind this node; `None` for
    /// synthesized directories (and for entries flattened away by a
    /// file/directory path conflict).
    raw: Option<EntryMeta>,
    /// Direct children node indexes, already in listing order.
    children: Vec<usize>,
}

/// A browse session over one archive: the path table plus the lazily used
/// reader. The reader is shared behind a mutex, so `read_entry` /
/// `extract_entry` can be called from several threads; the session itself is
/// `Send + Sync`.
pub struct ArchiveSession {
    archive: PathBuf,
    format: FormatId,
    password: Option<SecretBytes>,
    /// Manual name-encoding override the session was opened with.
    name_encoding: Option<NameEncoding>,
    /// Archive-level name-encoding summary of the decoded entries.
    encoding: Option<EncodingSummary>,
    registry: Arc<FormatRegistry>,
    reader: Mutex<Box<dyn ArchiveReader>>,
    nodes: Vec<VfsNode>,
    entries: Vec<ArchiveEntry>,
    index: BTreeMap<String, usize>,
    root_children: Vec<usize>,
}

impl std::fmt::Debug for ArchiveSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArchiveSession")
            .field("archive", &self.archive)
            .field("format", &self.format)
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

/// Open an archive as a browsable folder tree.
///
/// The format is probed from the file content; `password` is only required for
/// encrypted entries. For encrypted archives the password is validated at open
/// time when a small encrypted entry exists, so a wrong password fails here
/// with [ArchiveError::WrongPassword] instead of on the first read.
pub fn browse_open(archive: &Path, password: Option<&str>) -> tuckvyn_core::Result<ArchiveSession> {
    let password = password
        .filter(|p| !p.is_empty())
        .map(SecretBytes::from_password);
    browse_open_with_secret(archive, password.as_ref())
}

/// [browse_open] for callers that already hold a [SecretBytes] (the CLI, the
/// GUI): the plaintext never has to leave the wrapper.
pub fn browse_open_with_secret(
    archive: &Path,
    password: Option<&SecretBytes>,
) -> tuckvyn_core::Result<ArchiveSession> {
    browse_open_with_secret_and_encoding(archive, password, None)
}

/// [browse_open_with_secret] with an optional manual name-encoding override
/// for entries that carry no encoding flag (`None` = automatic detection).
pub fn browse_open_with_secret_and_encoding(
    archive: &Path,
    password: Option<&SecretBytes>,
    name_encoding: Option<NameEncoding>,
) -> tuckvyn_core::Result<ArchiveSession> {
    let registry = Arc::new(FormatRegistry::new());
    let codec = crate::service::codec_provider();
    let password = password.cloned();
    let mut reader = engine::open_reader_with_encoding(
        &registry,
        archive,
        password.as_ref(),
        codec,
        name_encoding,
    )?;
    let format = reader.format();

    let mut raws = Vec::new();
    for item in reader.iter_entries() {
        raws.push(item?);
    }

    let session = ArchiveSession::new(
        archive.to_path_buf(),
        registry,
        format,
        password,
        name_encoding,
        reader,
        raws,
    );
    session.probe_password()?;
    Ok(session)
}

impl ArchiveSession {
    fn new(
        archive: PathBuf,
        registry: Arc<FormatRegistry>,
        format: FormatId,
        password: Option<SecretBytes>,
        name_encoding: Option<NameEncoding>,
        reader: Box<dyn ArchiveReader>,
        raws: Vec<EntryMeta>,
    ) -> Self {
        let encoding = EncodingSummary::from_paths(raws.iter().map(|m| &m.path));
        let nodes = build_nodes(raws);
        let entries = nodes.iter().map(|n| n.entry.clone()).collect();

        let mut index = BTreeMap::new();
        for (i, node) in nodes.iter().enumerate() {
            index.insert(node.entry.path.clone(), i);
        }

        let parents: Vec<Option<String>> = nodes
            .iter()
            .map(|n| parent_dir(&n.entry.path).map(str::to_string))
            .collect();

        let mut nodes = nodes;
        let mut root_children = Vec::new();
        for (i, parent) in parents.iter().enumerate() {
            match parent.as_deref() {
                None => root_children.push(i),
                Some(parent) => match index.get(parent) {
                    Some(&parent_index) => nodes[parent_index].children.push(i),
                    // Cannot happen: every parent is synthesized, but a missing
                    // parent must never hide an entry - keep it at the root.
                    None => root_children.push(i),
                },
            }
        }

        Self {
            archive,
            format,
            password,
            name_encoding,
            encoding,
            registry,
            reader: Mutex::new(reader),
            nodes,
            entries,
            index,
            root_children,
        }
    }

    /// Path of the archive this session was opened on.
    pub fn archive(&self) -> &Path {
        &self.archive
    }

    /// Detected archive format.
    pub fn format(&self) -> FormatId {
        self.format
    }

    /// Archive-level name-encoding summary of the decoded entries, or `None`
    /// for an empty archive.
    pub fn encoding(&self) -> Option<EncodingSummary> {
        self.encoding
    }

    /// Manual name-encoding override the session was opened with, if any.
    pub fn name_encoding(&self) -> Option<NameEncoding> {
        self.name_encoding
    }

    /// True when at least one entry is encrypted.
    pub fn is_encrypted(&self) -> bool {
        self.entries.iter().any(|entry| entry.encrypted)
    }

    /// Every visible node in listing order: directories first, then case
    /// insensitive path order (exact bytes break ties).
    pub fn entries(&self) -> &[ArchiveEntry] {
        &self.entries
    }

    /// Look one node up without erroring; `None` when the path does not exist.
    pub fn entry(&self, path: &str) -> Option<&ArchiveEntry> {
        let key = normalize_path(path);
        self.index.get(&key).map(|&i| &self.nodes[i].entry)
    }

    /// List the direct children of a directory. `""` and `"/"` address the
    /// archive root; trailing slashes are ignored. Unknown or non-directory
    /// paths yield an empty listing (use [Self::try_list_dir] to distinguish).
    pub fn list_dir(&self, dir: &str) -> Vec<ArchiveEntry> {
        self.try_list_dir(dir).unwrap_or_default()
    }

    /// Fallible variant of [Self::list_dir]: an unknown path is reported as
    /// [io::ErrorKind::NotFound] and a file path as `InvalidInput`.
    pub fn try_list_dir(&self, dir: &str) -> std::result::Result<Vec<ArchiveEntry>, ArchiveError> {
        let key = normalize_path(dir);
        let children = if key.is_empty() {
            &self.root_children
        } else {
            let index = self
                .index
                .get(&key)
                .copied()
                .ok_or_else(|| not_found(dir))?;
            let node = &self.nodes[index];
            if !node.entry.is_dir {
                return Err(not_a_directory(&node.entry.path));
            }
            &node.children
        };
        Ok(children
            .iter()
            .map(|&i| self.nodes[i].entry.clone())
            .collect())
    }

    /// Read one entry into memory, with a hard cap.
    ///
    /// `limit` is the caller budget; the effective cap is
    /// `min(limit, `[`MAX_READ_ENTRY_BYTES`]`)`. A declared size above the cap
    /// fails before any decompression, and the stream is also checked while
    /// reading so bodies that grow past the declared size cannot exhaust
    /// memory. The error is recoverable: the session stays usable.
    pub fn read_entry(&self, path: &str, limit: u64) -> tuckvyn_core::Result<Vec<u8>> {
        self.read_entry_inner(path, limit)
    }

    fn read_entry_inner(
        &self,
        path: &str,
        limit: u64,
    ) -> std::result::Result<Vec<u8>, ArchiveError> {
        let cap = limit.min(MAX_READ_ENTRY_BYTES);
        let node = self.node(path)?;
        if node.entry.is_dir {
            return Err(not_a_directory(&node.entry.path));
        }
        if let Some(size) = node.entry.size
            && size > cap
        {
            return Err(limit_exceeded(size, cap));
        }
        let raw = node.raw.clone().ok_or_else(|| {
            ArchiveError::internal(format!(
                "entry '{}' has no archive payload",
                node.entry.path
            ))
        })?;

        let mut guard = self.lock_reader();
        let mut stream = guard.open_entry(raw.id)?;
        let mut out = Vec::new();
        read_limited(&mut *stream, cap, &node.entry.path, |chunk| {
            out.extend_from_slice(chunk)
        })?;
        Ok(out)
    }

    /// Extract one entry through the security pipeline.
    ///
    /// Path validation, device-name checks, quotas, staging and the atomic
    /// commit are all owned by [tuckvyn_security]; a rejected name (including
    /// archive entries such as `../evil.txt`) fails with
    /// [ArchiveError::Security] and writes nothing.
    pub fn extract_entry(&self, path: &str, dest: &Path) -> tuckvyn_core::Result<()> {
        let cancel = CancelToken::new();
        self.extract_entry_with(path, dest, &cancel, &mut |_| {})
    }

    /// Extract one entry, reporting progress through [ExtractProgress] and
    /// honouring cooperative cancellation.
    pub fn extract_entry_with(
        &self,
        path: &str,
        dest: &Path,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&ExtractProgress),
    ) -> tuckvyn_core::Result<()> {
        self.extract_entry_inner(path, dest, cancel, progress)
    }

    fn extract_entry_inner(
        &self,
        path: &str,
        dest: &Path,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&ExtractProgress),
    ) -> std::result::Result<(), ArchiveError> {
        if cancel.is_cancelled() {
            return Err(ArchiveError::Cancelled);
        }
        let node = self.node(path)?;
        let mut session = ExtractSession::new(dest, ExtractPolicy::default())?;
        session.set_expected_entries(1)?;
        let cancel_fn = || cancel.is_cancelled();

        let (raw, status) = if node.entry.is_dir {
            let raw = node
                .raw
                .clone()
                .unwrap_or_else(|| synthesized_dir_meta(&node.entry.path));
            let mut empty = io::empty();
            let status = session.extract_entry(&raw, &mut empty, &cancel_fn, &mut *progress)?;
            (raw, status)
        } else {
            let raw = node.raw.clone().ok_or_else(|| {
                ArchiveError::internal(format!(
                    "entry '{}' has no archive payload",
                    node.entry.path
                ))
            })?;
            if matches!(raw.kind, EntryKind::File) {
                let mut guard = self.lock_reader();
                let mut stream = guard.open_entry(raw.id)?;
                let status =
                    session.extract_entry(&raw, &mut *stream, &cancel_fn, &mut *progress)?;
                (raw, status)
            } else {
                // Links and special entries are routed to the pipeline so it can
                // apply the link policy (and record the rejection itself).
                let mut empty = io::empty();
                let status = session.extract_entry(&raw, &mut empty, &cancel_fn, &mut *progress)?;
                (raw, status)
            }
        };

        finish_single(session, &raw, status, &node.entry.path)
    }

    /// Extract every visible node into `dest` through the security pipeline.
    ///
    /// Existing files are never overwritten (`ConflictPolicy::Fail`): a
    /// pre-existing target is counted as failed and left untouched.
    pub fn extract_all(&self, dest: &Path) -> tuckvyn_core::Result<ExtractSummary> {
        let cancel = CancelToken::new();
        self.extract_all_with(dest, &cancel, &mut |_| {})
    }

    /// Extract every visible node, reporting [Progress] and honouring
    /// cooperative cancellation.
    pub fn extract_all_with(
        &self,
        dest: &Path,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&Progress),
    ) -> tuckvyn_core::Result<ExtractSummary> {
        let request = ExtractRequest {
            archive: self.archive.clone(),
            destination: dest.to_path_buf(),
            entries: ExtractEntries::All,
            conflict: ConflictPolicy::Fail,
            password: self.password.clone(),
        };
        let outcome = engine::extract_archive_with_encoding(
            &self.registry,
            &request,
            self.name_encoding,
            cancel,
            progress,
        )?;
        Ok(ExtractSummary {
            entries_written: outcome.entries_written,
            entries_failed: outcome.entries_failed,
            entries_skipped: outcome.entries_skipped,
            bytes_written: outcome.bytes_written,
            warnings: outcome.warnings,
        })
    }

    fn lock_reader(&self) -> MutexGuard<'_, Box<dyn ArchiveReader>> {
        self.reader
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn node(&self, path: &str) -> std::result::Result<&VfsNode, ArchiveError> {
        let key = normalize_path(path);
        self.index
            .get(&key)
            .map(|&i| &self.nodes[i])
            .ok_or_else(|| not_found(path))
    }

    /// Validate the password eagerly on one small encrypted entry so that
    /// `browse_open` fails with a precise error instead of deferring it to the
    /// first read. Larger (or non-probeable) entries stay lazy.
    fn probe_password(&self) -> std::result::Result<(), ArchiveError> {
        if self.password.is_none() {
            return Ok(());
        }
        let Some(target) = self.entries.iter().find(|entry| {
            entry.encrypted && !entry.is_dir && entry.size.unwrap_or(0) <= PASSWORD_PROBE_LIMIT
        }) else {
            return Ok(());
        };
        let node = self.node(&target.path)?;
        let Some(raw) = node.raw.as_ref() else {
            return Ok(());
        };
        if !matches!(raw.kind, EntryKind::File) {
            return Ok(());
        }

        let mut guard = self.lock_reader();
        let mut stream = match guard.open_entry(raw.id) {
            Ok(stream) => stream,
            Err(error @ (ArchiveError::PasswordRequired | ArchiveError::WrongPassword)) => {
                return Err(error);
            }
            // Other open errors are reported when the entry is actually read.
            Err(_) => return Ok(()),
        };

        let mut buf = vec![0u8; READ_CHUNK];
        let error = loop {
            match stream.read(&mut buf) {
                Ok(0) => return Ok(()),
                Ok(_) => continue,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => break classify_stream_error(error, &target.path),
            }
        };
        match error {
            ArchiveError::WrongPassword | ArchiveError::PasswordRequired => Err(error),
            _ => Ok(()),
        }
    }
}

fn build_nodes(raws: Vec<EntryMeta>) -> Vec<VfsNode> {
    // First occurrence of a normalized path wins; a file and a directory that
    // normalize to the same path keep the directory (a path that is used as a
    // directory must never be readable as a file).
    let mut first: BTreeMap<String, EntryMeta> = BTreeMap::new();
    let mut dir_paths: HashSet<String> = HashSet::new();
    for meta in raws {
        let Some(path) = normalize_path_opt(&meta.path.display) else {
            continue;
        };
        if matches!(meta.kind, EntryKind::Dir) {
            dir_paths.insert(path.clone());
        }
        first.entry(path).or_insert(meta);
    }

    // Synthesize every directory that is missing from the archive.
    let mut parent_dirs: HashSet<String> = HashSet::new();
    for path in first.keys().chain(dir_paths.iter()) {
        let mut current = path.as_str();
        while let Some((parent, _)) = current.rsplit_once('/') {
            parent_dirs.insert(parent.to_string());
            current = parent;
        }
    }

    let mut paths: Vec<String> = first.keys().chain(parent_dirs.iter()).cloned().collect();
    paths.sort();
    paths.dedup();

    let mut nodes: Vec<VfsNode> = Vec::with_capacity(paths.len());
    for path in paths {
        let raw = first.remove(&path);
        let (entry, raw) = if dir_paths.contains(&path) {
            match raw {
                Some(meta) if matches!(meta.kind, EntryKind::Dir) => {
                    (entry_from_meta(&meta, path.clone()), Some(meta))
                }
                _ => (synthetic_entry(&path), None),
            }
        } else if let Some(meta) = raw {
            (entry_from_meta(&meta, path), Some(meta))
        } else {
            (synthetic_entry(&path), None)
        };
        nodes.push(VfsNode {
            entry,
            raw,
            children: Vec::new(),
        });
    }

    // Stable listing order: directories first, then case insensitive path
    // order with the exact path as tie breaker.
    nodes.sort_by(|a, b| {
        b.entry
            .is_dir
            .cmp(&a.entry.is_dir)
            .then_with(|| {
                a.entry
                    .path
                    .to_lowercase()
                    .cmp(&b.entry.path.to_lowercase())
            })
            .then_with(|| a.entry.path.cmp(&b.entry.path))
    });
    nodes
}

fn entry_from_meta(meta: &EntryMeta, path: String) -> ArchiveEntry {
    ArchiveEntry {
        path,
        is_dir: matches!(meta.kind, EntryKind::Dir),
        size: meta.size,
        packed_size: meta.compressed_size,
        modified: meta.mtime.map(|stamp| stamp.secs),
        encrypted: meta.encrypted.is_some(),
    }
}

fn synthetic_entry(path: &str) -> ArchiveEntry {
    ArchiveEntry {
        path: path.to_string(),
        is_dir: true,
        size: None,
        packed_size: None,
        modified: None,
        encrypted: false,
    }
}

fn synthesized_dir_meta(path: &str) -> EntryMeta {
    EntryMeta::new(
        EntryId(0),
        ArchPath::from_utf8(path.to_string()),
        EntryKind::Dir,
    )
}

/// Normalize an archive path: backslashes become separators, empty and `.`
/// components disappear, `..` pops (and is clamped at the root), and the result
/// has no leading or trailing slash. `""` addresses the archive root.
pub fn normalize_path(path: &str) -> String {
    normalize_path_opt(path).unwrap_or_default()
}

fn normalize_path_opt(path: &str) -> Option<String> {
    let replaced = path.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for part in replaced.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn parent_dir(path: &str) -> Option<&str> {
    path.rsplit_once('/').map(|(parent, _)| parent)
}

fn read_limited(
    reader: &mut dyn Read,
    cap: u64,
    context: &str,
    mut on_chunk: impl FnMut(&[u8]),
) -> std::result::Result<(), ArchiveError> {
    let mut buf = vec![0u8; READ_CHUNK];
    let mut total: u64 = 0;
    loop {
        match reader.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => {
                total = total.saturating_add(n as u64);
                if total > cap {
                    return Err(limit_exceeded(total, cap));
                }
                on_chunk(&buf[..n]);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(classify_stream_error(error, context)),
        }
    }
}

fn classify_stream_error(error: io::Error, context: &str) -> ArchiveError {
    if let Some(inner) = error.get_ref().and_then(|inner| inner.downcast_ref()) {
        match inner {
            ArchiveError::WrongPassword => return ArchiveError::WrongPassword,
            ArchiveError::PasswordRequired => return ArchiveError::PasswordRequired,
            other => {
                return ArchiveError::corrupt(format!("{context}: {other}"));
            }
        }
    }
    match error.kind() {
        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => {
            ArchiveError::corrupt(format!("{context}: {error}"))
        }
        io::ErrorKind::PermissionDenied => {
            ArchiveError::PermissionDenied(format!("{context}: {error}"))
        }
        _ => ArchiveError::Io(error),
    }
}

fn finish_single(
    session: ExtractSession,
    raw: &EntryMeta,
    status: EntryStatus,
    display: &str,
) -> std::result::Result<(), ArchiveError> {
    let stats = session.into_stats();
    match status {
        EntryStatus::Written(_) => Ok(()),
        EntryStatus::Skipped => Err(explain_skipped(raw, display)),
        EntryStatus::Failed => Err(explain_failed(&stats, display)),
    }
}

fn explain_skipped(raw: &EntryMeta, display: &str) -> ArchiveError {
    if !matches!(raw.kind, EntryKind::File | EntryKind::Dir) {
        return ArchiveError::Security(SecurityError::LinkNotAllowed);
    }
    match sanitize_entry_path_with_depth(&raw.path.display, DEFAULT_MAX_DEPTH) {
        Err(error) => ArchiveError::Security(error),
        Ok(_) => ArchiveError::internal(format!("extraction of '{display}' was skipped")),
    }
}

fn explain_failed(stats: &ExtractStats, display: &str) -> ArchiveError {
    match stats.failures.last() {
        Some(failure) => archive_error_for_code(failure.code.as_str(), &failure.message, display),
        None => ArchiveError::internal(format!("extraction of '{display}' failed")),
    }
}

/// Rebuild the concrete error from the stable `E_*` code the security pipeline
/// recorded, so callers (CLI included) get the same variant as a direct error.
fn archive_error_for_code(code: &str, message: &str, display: &str) -> ArchiveError {
    match code {
        "E_PASSWORD_REQUIRED" => ArchiveError::PasswordRequired,
        "E_WRONG_PASSWORD" => ArchiveError::WrongPassword,
        "E_CANCELLED" => ArchiveError::Cancelled,
        "E_LIMIT_EXCEEDED" => ArchiveError::LimitExceeded(message.to_string()),
        "E_UNSUPPORTED_FORMAT" => ArchiveError::UnsupportedFormat,
        "E_UNSUPPORTED_FEATURE" => {
            ArchiveError::UnsupportedFeature("entry extraction is not supported by this format")
        }
        "E_CORRUPT_ARCHIVE" => ArchiveError::corrupt(format!("{display}: {message}")),
        "E_CONFLICT" => ArchiveError::Conflict(format!("{display}: {message}")),
        "E_SECURITY_PATH_TRAVERSAL" => ArchiveError::Security(SecurityError::PathTraversal),
        "E_SECURITY_ABSOLUTE_PATH" => ArchiveError::Security(SecurityError::AbsolutePath),
        "E_SECURITY_DEVICE_NAME" => ArchiveError::Security(SecurityError::WindowsDeviceName),
        "E_SECURITY_ADS" => ArchiveError::Security(SecurityError::AlternateDataStream),
        "E_SECURITY_TOO_DEEP" => ArchiveError::Security(SecurityError::TooDeep),
        "E_SECURITY_LINK_NOT_ALLOWED" => ArchiveError::Security(SecurityError::LinkNotAllowed),
        "E_SECURITY_TARGET_OUTSIDE_ROOT" => {
            ArchiveError::Security(SecurityError::TargetOutsideRoot)
        }
        "E_SECURITY_LINK_IN_TARGET" => ArchiveError::Security(SecurityError::LinkInTarget),
        "E_SECURITY_REPARSE_POINT" => ArchiveError::Security(SecurityError::ReparsePoint),
        "E_SECURITY_INVALID_NAME" => ArchiveError::Security(SecurityError::InvalidName),
        "E_SECURITY_NUL" => ArchiveError::Security(SecurityError::NulByte),
        "E_SECURITY_CONTROL_CHAR" => ArchiveError::Security(SecurityError::ControlChar),
        "E_SECURITY_NAME_TOO_LONG" => ArchiveError::Security(SecurityError::NameTooLong),
        "E_LIMIT_ENTRIES" => ArchiveError::Security(SecurityError::TooManyEntries),
        "E_LIMIT_ENTRY_BYTES" => ArchiveError::Security(SecurityError::QuotaEntry),
        "E_LIMIT_TOTAL_BYTES" => ArchiveError::Security(SecurityError::QuotaTotal),
        "E_STAGING_UNAVAILABLE" => ArchiveError::Security(SecurityError::StagingUnavailable),
        "E_IO_PERMISSION" => ArchiveError::PermissionDenied(format!("{display}: {message}")),
        "E_IO" => ArchiveError::Io(io::Error::other(format!("{display}: {message}"))),
        _ => ArchiveError::internal(format!("{display}: {message} ({code})")),
    }
}

fn limit_exceeded(size: u64, cap: u64) -> ArchiveError {
    ArchiveError::LimitExceeded(format!(
        "entry needs {size} bytes but the read limit is {cap} bytes"
    ))
}

fn not_found(requested: &str) -> ArchiveError {
    ArchiveError::Io(io::Error::new(
        io::ErrorKind::NotFound,
        format!("entry '{requested}' not found in the archive"),
    ))
}

fn not_a_directory(path: &str) -> ArchiveError {
    ArchiveError::Io(io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("'{path}' is not a directory"),
    ))
}

#[allow(dead_code)]
fn assert_send_sync<T: Send + Sync>() {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    use tuckvyn_codec::CreateCtx;
    use tuckvyn_core::{AddSource, AddSpec, CreateSpec, EncryptionKind, EncryptionSpec};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "tuckvyn-browse-{}-{id}-{stamp}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).expect("create temp dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    enum Item<'a> {
        File(&'a [u8]),
        Dir,
    }

    fn build_archive(
        dir: &Path,
        file_name: &str,
        format: FormatId,
        password: Option<&str>,
        items: &[(&str, Item)],
    ) -> PathBuf {
        let mut spec = CreateSpec::new(format);
        if let Some(password) = password {
            spec.encrypt = Some(EncryptionSpec {
                kind: EncryptionKind::Aes256,
                password: SecretBytes::from_password(password),
            });
        }

        let staging = dir.join(format!("{file_name}.staging"));
        let final_path = dir.join(file_name);
        let registry = FormatRegistry::new();
        let codec = crate::service::codec_provider();
        let ctx = CreateCtx {
            temp_path: staging.clone(),
            codec,
        };
        let mut writer = registry
            .create(&final_path, &spec, &ctx)
            .expect("create archive writer");

        let dir_source = dir.join("__dir__");
        fs::create_dir_all(&dir_source).expect("create dir source");

        for (name, item) in items {
            let arcname = ArchPath::from_utf8(*name);
            let result = match item {
                Item::File(data) => {
                    let src = dir.join(format!(
                        "src-{}.bin",
                        NEXT_ID.fetch_add(1, Ordering::Relaxed)
                    ));
                    fs::write(&src, data).expect("write source file");
                    writer.add(AddSource::with_arcname(&src, arcname), AddSpec::default())
                }
                Item::Dir => writer.add(
                    AddSource::with_arcname(&dir_source, arcname),
                    AddSpec::default(),
                ),
            };
            result.expect("add archive entry");
        }
        writer.finish().expect("finish archive");
        if staging.exists() {
            if final_path.exists() {
                let _ = fs::remove_file(&final_path);
            }
            fs::rename(&staging, &final_path).expect("move archive into place");
        }
        final_path
    }

    fn paths(entries: &[ArchiveEntry]) -> Vec<String> {
        entries.iter().map(|entry| entry.path.clone()).collect()
    }

    fn assert_code(error: ArchiveError, expected: &str) {
        assert_eq!(
            error.code().as_str(),
            expected,
            "unexpected archive error: {error}"
        );
    }

    fn zip_with_standard_layout(dir: &Path) -> PathBuf {
        build_archive(
            dir,
            "standard.zip",
            FormatId::Zip,
            None,
            &[
                ("docs/readme.txt", Item::File(b"readme")),
                ("docs/sub/deep.txt", Item::File(b"deep")),
                ("empty_dir", Item::Dir),
                ("implicit/inner.txt", Item::File(b"inner")),
                ("root.txt", Item::File(b"root")),
            ],
        )
    }

    #[test]
    fn zip_lists_roots_subdirectories_and_synthesized_dirs() {
        let dir = TempDir::new();
        let archive = zip_with_standard_layout(dir.path());

        let session = browse_open(&archive, None).expect("open zip");

        // Directories first, then case insensitive path order.
        assert_eq!(
            paths(session.entries()),
            vec![
                "docs",
                "docs/sub",
                "empty_dir",
                "implicit",
                "docs/readme.txt",
                "docs/sub/deep.txt",
                "implicit/inner.txt",
                "root.txt",
            ]
        );

        // Root listing: synthesized "implicit" appears as a directory.
        let root = session.list_dir("");
        assert_eq!(
            paths(&root),
            vec!["docs", "empty_dir", "implicit", "root.txt"]
        );
        assert!(root.iter().all(|entry| entry.path != "/"));
        assert!(root.iter().filter(|entry| entry.is_dir).count() == 3);

        // Multilevel paths and trailing slashes resolve to the same node.
        for listing in ["docs", "docs/", "/docs", "//docs/"] {
            let entries = session.list_dir(listing);
            assert_eq!(
                paths(&entries),
                vec!["docs/sub", "docs/readme.txt"],
                "listing for {listing}"
            );
        }
        assert_eq!(
            paths(&session.list_dir("docs/sub")),
            vec!["docs/sub/deep.txt"]
        );
        assert_eq!(
            paths(&session.list_dir("implicit")),
            vec!["implicit/inner.txt"]
        );
        assert_eq!(paths(&session.list_dir("empty_dir")), Vec::<String>::new());

        // Metadata comes from the real entry where one exists.
        let readme = session.entry("docs/readme.txt").expect("readme entry");
        assert_eq!(readme.size, Some(6));
        assert!(!readme.is_dir);
        assert!(!readme.encrypted);
        let docs = session.entry("docs").expect("synthesized docs dir");
        assert!(docs.is_dir);
        assert!(docs.size.is_none());

        assert_eq!(
            session.read_entry("docs/readme.txt", 1024).expect("read"),
            b"readme"
        );

        // listings are stable across calls and re-opens
        assert_eq!(paths(&session.list_dir("")), paths(&session.list_dir("")));
        let reopened = browse_open(&archive, None).expect("reopen zip");
        assert_eq!(reopened.entries(), session.entries());
    }

    #[test]
    fn unicode_paths_list_and_read() {
        let dir = TempDir::new();
        let archive = build_archive(
            dir.path(),
            "unicode.zip",
            FormatId::Zip,
            None,
            &[
                ("文档/说明.txt", Item::File("内容".as_bytes())),
                ("sub/ünïcode-名字.txt", Item::File(b"unicode")),
            ],
        );

        let session = browse_open(&archive, None).expect("open unicode zip");
        assert_eq!(
            paths(&session.list_dir("文档")),
            vec!["文档/说明.txt".to_string()]
        );
        assert_eq!(
            session
                .read_entry("文档/说明.txt", 64)
                .expect("read unicode entry"),
            "内容".as_bytes()
        );
        assert_eq!(
            paths(&session.list_dir("sub")),
            vec!["sub/ünïcode-名字.txt".to_string()]
        );
        assert_eq!(
            session
                .read_entry("/sub/ünïcode-名字.txt", 64)
                .expect("read unicode entry with leading slash"),
            b"unicode"
        );
    }

    #[test]
    fn corrupt_archive_is_rejected() {
        let dir = TempDir::new();
        let broken = dir.path().join("broken.zip");
        fs::write(&broken, vec![0x41u8; 1024]).expect("write garbage");

        let error = browse_open(&broken, None).expect_err("corrupt archive must not open");
        assert_code(error, "E_CORRUPT_ARCHIVE");

        let missing = dir.path().join("missing.zip");
        let error = browse_open(&missing, None).expect_err("missing archive must not open");
        assert_code(error, "E_IO");
    }

    #[test]
    fn wrong_and_missing_password_are_reported() {
        let dir = TempDir::new();
        let zip = build_archive(
            dir.path(),
            "secret.zip",
            FormatId::Zip,
            Some("correct horse battery"),
            &[("secret.txt", Item::File(b"top secret"))],
        );

        let error = browse_open(&zip, Some("wrong")).expect_err("wrong zip password");
        assert_code(error, "E_WRONG_PASSWORD");

        // Without the password the archive opens (headers are readable) but the
        // entry cannot be read.
        let session = browse_open(&zip, None).expect("open without password");
        let error = session
            .read_entry("secret.txt", 1024)
            .expect_err("encrypted read");
        assert_code(error, "E_PASSWORD_REQUIRED");

        let session = browse_open(&zip, Some("correct horse battery")).expect("open with password");
        assert_eq!(
            session.read_entry("secret.txt", 1024).expect("read"),
            b"top secret"
        );

        let sevenz = build_archive(
            dir.path(),
            "secret.7z",
            FormatId::SevenZ,
            Some("pw-7z"),
            &[("secret.txt", Item::File(b"seven zip secret"))],
        );
        let error = browse_open(&sevenz, Some("nope")).expect_err("wrong 7z password");
        assert_code(error, "E_WRONG_PASSWORD");

        let session = browse_open(&sevenz, Some("pw-7z")).expect("open 7z with password");
        assert_eq!(
            session.read_entry("secret.txt", 1024).expect("read 7z"),
            b"seven zip secret"
        );
    }

    #[test]
    fn sevenz_lists_and_extracts() {
        let dir = TempDir::new();
        let archive = build_archive(
            dir.path(),
            "bundle.7z",
            FormatId::SevenZ,
            None,
            &[
                ("solid/a.txt", Item::File(b"alpha")),
                ("solid/b.txt", Item::File(b"beta")),
                ("top.txt", Item::File(b"top")),
            ],
        );

        let session = browse_open(&archive, None).expect("open 7z");
        assert_eq!(paths(&session.list_dir("")), vec!["solid", "top.txt"]);
        assert_eq!(
            paths(&session.list_dir("solid")),
            vec!["solid/a.txt", "solid/b.txt"]
        );
        assert_eq!(
            session.read_entry("solid/b.txt", 1024).expect("read"),
            b"beta"
        );

        let out = dir.path().join("out-7z");
        let summary = session.extract_all(&out).expect("extract 7z");
        assert_eq!(summary.entries_written, 3);
        assert_eq!(summary.entries_failed, 0);
        assert_eq!(fs::read(out.join("solid/a.txt")).expect("a.txt"), b"alpha");
        assert_eq!(fs::read(out.join("top.txt")).expect("top.txt"), b"top");
    }

    #[test]
    fn read_entry_enforces_limit_and_stays_usable() {
        let dir = TempDir::new();
        let payload: Vec<u8> = (0..100u8).collect();
        let archive = build_archive(
            dir.path(),
            "data.zip",
            FormatId::Zip,
            None,
            &[("data.bin", Item::File(&payload))],
        );
        let session = browse_open(&archive, None).expect("open zip");

        assert_code(
            session.read_entry("data.bin", 10).expect_err("limit 10"),
            "E_LIMIT_EXCEEDED",
        );
        assert_code(
            session.read_entry("data.bin", 0).expect_err("limit 0"),
            "E_LIMIT_EXCEEDED",
        );

        // Recoverable: the declared size allows the read and the session works.
        assert_eq!(
            session.read_entry("data.bin", 100).expect("exact size"),
            payload
        );
        assert_eq!(
            session
                .read_entry("data.bin", MAX_READ_ENTRY_BYTES)
                .expect("session stays usable"),
            payload
        );

        // u64::MAX is clamped to the hard cap and still succeeds for small data.
        assert_eq!(
            session.read_entry("data.bin", u64::MAX).expect("clamped"),
            payload
        );

        assert_code(
            session.read_entry("missing.bin", 10).expect_err("missing"),
            "E_IO",
        );
        assert_code(
            session.read_entry("", 10).expect_err("root is not a file"),
            "E_IO",
        );
    }

    #[test]
    fn path_traversal_entries_are_rejected_by_extraction() {
        let dir = TempDir::new();
        let archive = build_archive(
            dir.path(),
            "evil.zip",
            FormatId::Zip,
            None,
            &[
                ("../evil.txt", Item::File(b"pwned")),
                ("sub/../../escape.txt", Item::File(b"pwned2")),
            ],
        );

        let session = browse_open(&archive, None).expect("open evil zip");
        // The VFS exposes normalized names; the raw archive name is kept for
        // extraction, where the security pipeline rejects the traversal.
        assert_eq!(paths(session.entries()), vec!["escape.txt", "evil.txt"]);

        let out = dir.path().join("out-evil");
        let error = session
            .extract_entry("evil.txt", &out)
            .expect_err("traversal must fail");
        assert_code(error, "E_SECURITY_PATH_TRAVERSAL");
        assert!(!dir.path().join("evil.txt").exists());
        assert!(!out.join("evil.txt").exists());

        let error = session
            .extract_entry("escape.txt", &out)
            .expect_err("nested traversal must fail");
        assert_code(error, "E_SECURITY_PATH_TRAVERSAL");

        let summary = session
            .extract_all(&out)
            .expect("extract_all skips bad names");
        assert_eq!(summary.entries_written, 0);
        assert_eq!(summary.entries_failed, 0);
        assert_eq!(summary.entries_skipped, 2);
        assert!(!dir.path().join("escape.txt").exists());
        assert!(!out.join("escape.txt").exists());
    }

    #[test]
    fn tar_and_tar_gz_browse_and_read() {
        for (file_name, format) in [
            ("bundle.tar", FormatId::Tar),
            ("bundle.tar.gz", FormatId::TarGz),
        ] {
            let dir = TempDir::new();
            let archive = build_archive(
                dir.path(),
                file_name,
                format,
                None,
                &[
                    ("a/b.txt", Item::File(b"tar-b")),
                    ("a/c.txt", Item::File(b"tar-c")),
                    ("top.txt", Item::File(b"tar-top")),
                ],
            );

            let session = browse_open(&archive, None).expect("open tar");
            assert_eq!(paths(&session.list_dir("")), vec!["a", "top.txt"]);
            assert_eq!(paths(&session.list_dir("a")), vec!["a/b.txt", "a/c.txt"]);
            assert_eq!(
                session.read_entry("a/c.txt", 1024).expect("read tar entry"),
                b"tar-c"
            );

            let out = dir.path().join("out-tar");
            let summary = session.extract_all(&out).expect("extract tar");
            assert_eq!(summary.entries_written, 3);
            assert_eq!(fs::read(out.join("a/b.txt")).expect("b.txt"), b"tar-b");
        }
    }

    #[test]
    fn gz_exposes_its_single_entry() {
        let dir = TempDir::new();
        let content = b"single stream payload";
        let archive = build_archive(
            dir.path(),
            "payload.txt.gz",
            FormatId::Gz,
            None,
            &[("payload.txt", Item::File(content))],
        );

        let session = browse_open(&archive, None).expect("open gz");
        assert_eq!(paths(session.entries()), vec!["payload.txt"]);
        let entry = &session.entries()[0];
        assert!(!entry.is_dir);
        assert!(entry.size.is_none(), "gz cannot declare a size");
        assert_eq!(
            session.read_entry("payload.txt", 1024).expect("read gz"),
            content
        );
    }

    #[test]
    fn extract_all_reports_conflicts_and_extract_entry_is_cancellable() {
        let dir = TempDir::new();
        let archive = build_archive(
            dir.path(),
            "two.zip",
            FormatId::Zip,
            None,
            &[("a.txt", Item::File(b"A")), ("b.txt", Item::File(b"B"))],
        );
        let session = browse_open(&archive, None).expect("open zip");
        let out = dir.path().join("out-two");

        let summary = session.extract_all(&out).expect("extract");
        assert_eq!(summary.entries_written, 2);
        assert_eq!(summary.entries_failed, 0);
        assert_eq!(summary.entries_skipped, 0);
        assert_eq!(summary.bytes_written, 2);
        assert_eq!(fs::read(out.join("a.txt")).expect("a.txt"), b"A");

        // ConflictPolicy::Fail: existing targets are counted as failed and kept.
        let summary = session.extract_all(&out).expect("second extract");
        assert_eq!(summary.entries_written, 0);
        assert_eq!(summary.entries_failed, 2);
        assert_eq!(fs::read(out.join("b.txt")).expect("b.txt"), b"B");

        let error = session
            .extract_entry("a.txt", &out)
            .expect_err("conflict must fail");
        assert_code(error, "E_CONFLICT");

        let cancel = CancelToken::new();
        cancel.cancel();
        let error = session
            .extract_entry_with("a.txt", &out, &cancel, &mut |_| {})
            .expect_err("cancelled");
        assert_code(error, "E_CANCELLED");
        let error = session
            .extract_all_with(&out, &cancel, &mut |_| {})
            .expect_err("cancelled");
        assert_code(error, "E_CANCELLED");
    }

    #[test]
    fn normalize_path_rules() {
        assert_eq!(normalize_path(""), "");
        assert_eq!(normalize_path("/"), "");
        assert_eq!(normalize_path("a"), "a");
        assert_eq!(normalize_path("/a/b"), "a/b");
        assert_eq!(normalize_path("a//b/"), "a/b");
        assert_eq!(normalize_path("./a/./b"), "a/b");
        assert_eq!(normalize_path("a\\b"), "a/b");
        assert_eq!(normalize_path("a/../b"), "b");
        assert_eq!(normalize_path("../a"), "a");
        assert_eq!(normalize_path("a/b/../../.."), "");
        assert_eq!(normalize_path(".."), "");
        assert_eq!(normalize_path("文档/说明.txt"), "文档/说明.txt");
    }

    #[test]
    fn session_is_send_and_sync() {
        assert_send_sync::<ArchiveSession>();
        assert_send_sync::<ArchiveEntry>();
        assert_send_sync::<ExtractSummary>();
    }
}
