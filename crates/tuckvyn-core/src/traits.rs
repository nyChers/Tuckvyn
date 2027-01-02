//! Archive reader/writer traits, add specs and the test sink.

use std::io::Read;
use std::path::PathBuf;

use crate::error::ArchiveError;
use crate::model::{
    ArchPath, CompressionLevel, CreateSpec, EncryptionSpec, EntryId, EntryKind, EntryMeta,
    FormatCapabilities, FormatId, Method, ProbeScore, TimeStamp,
};
use crate::secret::SecretBytes;

/// A file or directory on the local filesystem to be added to an archive.
#[derive(Clone, Debug)]
pub struct AddSource {
    /// Path on disk. The writer reads it; it never writes to it.
    pub path: PathBuf,
    /// Name inside the archive. `None` lets the writer use the file name.
    pub arcname: Option<ArchPath>,
}

impl AddSource {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            arcname: None,
        }
    }

    pub fn with_arcname(path: impl Into<PathBuf>, arcname: ArchPath) -> Self {
        Self {
            path: path.into(),
            arcname: Some(arcname),
        }
    }
}

/// Per-entry options for `ArchiveWriter::add`. `None` falls back to the
/// archive-level `CreateSpec`.
#[derive(Clone, Debug, Default)]
pub struct AddSpec {
    pub method: Option<Method>,
    pub level: Option<CompressionLevel>,
    pub mtime: Option<TimeStamp>,
    /// POSIX mode (already masked to 0o777 by the caller).
    pub unix_mode: Option<u32>,
    /// Per-entry encryption override; usually `None` (archive-level `CreateSpec` applies).
    pub encryption: Option<EncryptionSpec>,
}

/// Summary returned when a writer finishes successfully.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WriteSummary {
    pub entries: u64,
    pub bytes_in: u64,
    pub bytes_out: u64,
    pub warnings: Vec<String>,
}

/// Consumer of `ArchiveReader::test`: discards data and records per-entry results.
pub trait TestSink {
    fn on_entry_start(&mut self, _meta: &EntryMeta) {}
    fn write(&mut self, _data: &[u8]) {}
    fn on_entry_result(&mut self, _meta: &EntryMeta, _result: &Result<(), ArchiveError>) {}
    fn on_archive_result(&mut self, _result: &Result<(), ArchiveError>) {}

    /// Whether the caller asked to abort the verification.
    ///
    /// Runners check this between entries and between chunks and return
    /// [`ArchiveError::Cancelled`] promptly when it becomes `true`. The
    /// default is `false`, so a sink that never cancels keeps the previous
    /// behaviour.
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// A default sink that only counts entries and failures.
#[derive(Debug, Default)]
pub struct CountingTestSink {
    pub ok: u64,
    pub failed: u64,
    pub bytes: u64,
    pub failures: Vec<(EntryId, String)>,
}

impl TestSink for CountingTestSink {
    fn write(&mut self, data: &[u8]) {
        self.bytes += data.len() as u64;
    }

    fn on_entry_result(&mut self, meta: &EntryMeta, result: &Result<(), ArchiveError>) {
        match result {
            Ok(()) => self.ok += 1,
            Err(e) => {
                self.failed += 1;
                self.failures.push((meta.id, e.to_string()));
            }
        }
    }
}

/// A decompressed entry stream. The stream owns the codec state; metadata is
/// the same snapshot the container reported.
pub trait EntryStream: Read {
    fn meta(&self) -> &EntryMeta;
}

/// Opened archive, random access by `EntryId`.
pub trait ArchiveReader: Send {
    fn format(&self) -> FormatId;
    fn capabilities(&self) -> FormatCapabilities;
    /// Number of entries.
    fn len(&self) -> u64;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn entry(&self, id: EntryId) -> Result<EntryMeta, ArchiveError>;

    fn iter_entries(&mut self) -> Box<dyn Iterator<Item = Result<EntryMeta, ArchiveError>> + '_>;

    /// Open the decompressed stream of one entry. Never writes to disk and
    /// never trusts a declared size for allocation.
    fn open_entry(&mut self, id: EntryId) -> Result<Box<dyn EntryStream + '_>, ArchiveError>;

    /// Open an independent, owned stream for concurrent reads / drag-out.
    /// Formats that cannot do random access keep the default `UnsupportedFeature`.
    fn open_entry_stream(
        &self,
        id: EntryId,
        password: Option<SecretBytes>,
    ) -> Result<Box<dyn EntryStream + Send>, ArchiveError> {
        let _ = (id, password);
        Err(ArchiveError::UnsupportedFeature("concurrent stream"))
    }

    /// Stream every entry through `sink`, validating checksums. Per-entry
    /// failures are reported to the sink and do not stop the pass; only fatal
    /// errors are returned.
    fn test(&mut self, sink: &mut dyn TestSink) -> Result<(), ArchiveError> {
        let mut ids: Vec<(EntryId, EntryMeta)> = Vec::new();
        for item in self.iter_entries() {
            let meta = item?;
            ids.push((meta.id, meta));
        }
        for (id, meta) in ids {
            if sink.is_cancelled() {
                return Err(ArchiveError::Cancelled);
            }
            sink.on_entry_start(&meta);
            if sink.is_cancelled() {
                return Err(ArchiveError::Cancelled);
            }
            if matches!(meta.kind, EntryKind::Dir) {
                sink.on_entry_result(&meta, &Ok(()));
                continue;
            }
            let result = (|| -> Result<(), ArchiveError> {
                let mut stream = self.open_entry(id)?;
                let mut buf = vec![0u8; 64 * 1024];
                loop {
                    if sink.is_cancelled() {
                        return Err(ArchiveError::Cancelled);
                    }
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => sink.write(&buf[..n]),
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(e) => return Err(ArchiveError::Io(e)),
                    }
                }
                Ok(())
            })();
            if matches!(&result, Err(ArchiveError::Cancelled)) {
                return Err(ArchiveError::Cancelled);
            }
            sink.on_entry_result(&meta, &result);
        }
        sink.on_archive_result(&Ok(()));
        Ok(())
    }

    /// Password hint stored in the archive (never a password).
    fn password_hint(&self) -> Option<String> {
        None
    }
}

/// Streaming archive writer. It writes to the path/temp path given at creation;
/// the final atomic rename is done outside (tuckvyn-security::AtomicCommit).
pub trait ArchiveWriter: Send {
    fn format(&self) -> FormatId;

    fn add(&mut self, src: AddSource, spec: AddSpec) -> Result<(), ArchiveError>;

    /// Finalize headers/trailers. Only a successful `finish` produces a valid archive.
    fn finish(self: Box<Self>) -> Result<WriteSummary, ArchiveError>;

    /// Abandon the archive and best-effort remove any partially written temp file.
    fn abort(self: Box<Self>);
}

/// Score returned by `FormatFactory::probe`; re-exported here for convenience.
pub type Probe = ProbeScore;

/// Common creation parameters shared by factories that want a typed bundle.
#[derive(Clone, Debug)]
pub struct FactoryCreate<'a> {
    pub spec: &'a CreateSpec,
}
