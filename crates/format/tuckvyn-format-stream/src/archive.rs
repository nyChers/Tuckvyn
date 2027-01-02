//! Single-stream archive reader/writer (gzip / bzip2 / xz / zstd / lz4).

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tuckvyn_codec::{
    CodecEncoder, CodecProvider, Crc32Hasher, CreateCtx, DeflateLevel, FormatFactory, OpenCtx,
};
use tuckvyn_core::{
    AddSource, AddSpec, ArchPath, ArchiveError, ArchiveReader, ArchiveWriter, CreateSpec, EntryId,
    EntryKind, EntryMeta, EntryStream, FormatCapabilities, FormatId, Method, MethodChoice,
    ProbeScore, TestSink, TimeStamp, WriteSummary,
};

use crate::frame::{FrameKind, FrameReader};
use crate::pipe::GzipPipe;

const CHUNK: usize = 64 * 1024;

/// Map a read error from an entry stream into an [`ArchiveError`], treating
/// truncation and integrity failures as corruption rather than plain IO.
fn classify_entry_error(e: io::Error) -> ArchiveError {
    match e.kind() {
        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => ArchiveError::CorruptArchive {
            detail: e.to_string(),
        },
        _ => ArchiveError::Io(e),
    }
}

/// The single entry stream of a stream archive.
struct SingleEntryStream {
    frame: FrameReader,
    meta: EntryMeta,
}

impl Read for SingleEntryStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.frame.read(buf)
    }
}

impl EntryStream for SingleEntryStream {
    fn meta(&self) -> &EntryMeta {
        &self.meta
    }
}

fn stream_name(path: &Path, kind: FrameKind) -> String {
    let base = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "data".to_string());
    let lower = base.to_ascii_lowercase();
    let suffixes: &[&str] = match kind {
        FrameKind::Gzip => &[".gz", ".gzip", ".tgz"],
        FrameKind::Bzip2 => &[".bz2", ".bzip2", ".tbz", ".tbz2"],
        FrameKind::Xz => &[".xz", ".txz"],
        FrameKind::Zstd => &[".zst", ".zstd", ".tzst"],
        FrameKind::Lz4 => &[".lz4"],
    };
    for suf in suffixes {
        if lower.ends_with(suf) && base.len() > suf.len() {
            return base[..base.len() - suf.len()].to_string();
        }
    }
    base
}

fn method_for(kind: FrameKind) -> Method {
    match kind {
        FrameKind::Gzip => Method::Deflate,
        FrameKind::Bzip2 => Method::Bzip2,
        FrameKind::Xz => Method::Xz,
        FrameKind::Zstd => Method::Zstd,
        FrameKind::Lz4 => Method::Lz4,
    }
}

fn caps_for(kind: FrameKind) -> FormatCapabilities {
    let mut caps = FormatCapabilities::NONE;
    caps.can_read = true;
    caps.write_methods = &[];
    caps.read_methods = match kind {
        FrameKind::Gzip => &[Method::Deflate],
        FrameKind::Bzip2 => &[Method::Bzip2],
        FrameKind::Xz => &[Method::Xz],
        FrameKind::Zstd => &[Method::Zstd],
        FrameKind::Lz4 => &[Method::Lz4],
    };
    if kind == FrameKind::Gzip {
        caps.can_write = true;
        caps.write_methods = &[Method::Deflate];
    }
    caps
}

fn lower_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn starts_with(head: &[u8], magic: &[u8]) -> bool {
    head.len() >= magic.len() && &head[..magic.len()] == magic
}

/// Probe a single-stream format from its magic bytes and file name.
fn probe_stream(
    path: &Path,
    head: &[u8],
    magic: &[u8],
    compound_suffixes: &[&str],
    suffix: &str,
) -> Option<ProbeScore> {
    let name = lower_name(path);
    let is_compound = compound_suffixes.iter().any(|s| name.ends_with(s));
    if starts_with(head, magic) {
        // A compound `.tar.*` name belongs to the TAR factory when the magic matches.
        if is_compound {
            Some(ProbeScore::MEDIUM)
        } else if name.ends_with(suffix) {
            Some(ProbeScore::STRONG)
        } else {
            Some(ProbeScore::MEDIUM)
        }
    } else if name.ends_with(suffix) && !is_compound {
        Some(ProbeScore::WEAK)
    } else {
        None
    }
}

/// Reader for a single-file compressed stream (.gz/.bz2/.xz/.zst/.lz4).
pub struct StreamArchiveReader {
    path: PathBuf,
    format: FormatId,
    kind: FrameKind,
    codec: Arc<dyn CodecProvider>,
    meta: EntryMeta,
    caps: FormatCapabilities,
}

impl StreamArchiveReader {
    fn open(
        path: &Path,
        format: FormatId,
        kind: FrameKind,
        ctx: &OpenCtx,
    ) -> Result<Self, ArchiveError> {
        let frame = FrameReader::open(path, kind, ctx.codec.clone())?;
        let file_len = std::fs::metadata(path).map_err(ArchiveError::Io)?.len();
        let name = stream_name(path, kind);
        let mut meta = EntryMeta::new(EntryId(0), ArchPath::from_utf8(name), EntryKind::File);
        meta.size = None;
        meta.compressed_size = Some(file_len);
        meta.method = Some(method_for(kind).name().to_string());
        if let Some(mtime) = frame.gzip_mtime {
            meta.mtime = Some(TimeStamp::new(mtime as i64, 0));
        }
        meta.crc32 = frame.gzip_crc32;
        Ok(Self {
            path: path.to_path_buf(),
            format,
            kind,
            codec: ctx.codec.clone(),
            meta,
            caps: caps_for(kind),
        })
    }

    fn open_decompressed(&self) -> Result<SingleEntryStream, ArchiveError> {
        let frame = FrameReader::open(&self.path, self.kind, self.codec.clone())?;
        Ok(SingleEntryStream {
            frame,
            meta: self.meta.clone(),
        })
    }
}

impl ArchiveReader for StreamArchiveReader {
    fn format(&self) -> FormatId {
        self.format
    }

    fn capabilities(&self) -> FormatCapabilities {
        self.caps
    }

    fn len(&self) -> u64 {
        1
    }

    fn entry(&self, id: EntryId) -> Result<EntryMeta, ArchiveError> {
        if id == EntryId(0) {
            Ok(self.meta.clone())
        } else {
            Err(ArchiveError::Io(io::Error::new(
                io::ErrorKind::NotFound,
                format!("entry {} does not exist in single-stream archive", id.0),
            )))
        }
    }

    fn iter_entries(&mut self) -> Box<dyn Iterator<Item = Result<EntryMeta, ArchiveError>> + '_> {
        Box::new(std::iter::once(Ok(self.meta.clone())))
    }

    fn open_entry(&mut self, id: EntryId) -> Result<Box<dyn EntryStream + '_>, ArchiveError> {
        if id != EntryId(0) {
            return Err(ArchiveError::Io(io::Error::new(
                io::ErrorKind::NotFound,
                format!("entry {} does not exist in single-stream archive", id.0),
            )));
        }
        Ok(Box::new(self.open_decompressed()?))
    }

    fn test(&mut self, sink: &mut dyn TestSink) -> Result<(), ArchiveError> {
        if sink.is_cancelled() {
            return Err(ArchiveError::Cancelled);
        }
        sink.on_entry_start(&self.meta);
        if sink.is_cancelled() {
            return Err(ArchiveError::Cancelled);
        }
        let result = (|| -> Result<(), ArchiveError> {
            let mut stream = self.open_decompressed()?;
            let mut buf = vec![0u8; CHUNK];
            loop {
                if sink.is_cancelled() {
                    return Err(ArchiveError::Cancelled);
                }
                match stream.read(&mut buf) {
                    Ok(0) => return Ok(()),
                    Ok(n) => sink.write(&buf[..n]),
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(classify_entry_error(e)),
                }
            }
        })();
        if matches!(&result, Err(ArchiveError::Cancelled)) {
            return Err(ArchiveError::Cancelled);
        }
        sink.on_entry_result(&self.meta, &result);
        sink.on_archive_result(&result);
        result
    }
}

/// Gzip writing pipeline: deflate encoder + CRC-32 + ISIZE trailer.
pub(crate) struct GzipOut {
    pub(crate) file: std::io::BufWriter<File>,
    encoder: CodecEncoder,
    crc: Box<dyn Crc32Hasher>,
    pub(crate) bytes_in: u64,
    bytes_out: u64,
}

impl GzipOut {
    /// Create the output pipeline and emit a 10-byte gzip member header.
    pub(crate) fn new(
        file: File,
        codec: &dyn CodecProvider,
        level: DeflateLevel,
        mtime: Option<u32>,
    ) -> Result<Self, ArchiveError> {
        if !codec.caps().can_deflate_encode() {
            return Err(ArchiveError::UnsupportedFeature(
                "deflate encoder is not available in the selected codec mode",
            ));
        }
        let mut out = Self {
            file: std::io::BufWriter::new(file),
            encoder: codec.deflate_encoder(level)?,
            crc: codec.checksum().crc32_new(),
            bytes_in: 0,
            bytes_out: 0,
        };
        let mut header = [0u8; 10];
        header[0] = 0x1f;
        header[1] = 0x8b;
        header[2] = 8;
        header[3] = 0; // no flags
        header[4..8].copy_from_slice(&mtime.unwrap_or(0).to_le_bytes());
        header[8] = 0; // XFL
        header[9] = 255; // OS unknown
        out.file.write_all(&header).map_err(ArchiveError::Io)?;
        out.bytes_out += 10;
        Ok(out)
    }

    /// Feed plaintext through the deflate encoder and write produced bytes.
    pub(crate) fn write_plain(&mut self, data: &[u8]) -> Result<(), ArchiveError> {
        if !data.is_empty() {
            self.crc.update(data);
            self.bytes_in += data.len() as u64;
            self.encoder.write_all(data).map_err(ArchiveError::Io)?;
        }
        self.drain()
    }

    fn drain(&mut self) -> Result<(), ArchiveError> {
        let mut buf = [0u8; CHUNK];
        loop {
            match self.encoder.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    self.file.write_all(&buf[..n]).map_err(ArchiveError::Io)?;
                    self.bytes_out += n as u64;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(ArchiveError::Io(e)),
            }
        }
        Ok(())
    }

    /// Finish the deflate stream and write the CRC-32 + ISIZE trailer.
    /// Returns the total number of gzip bytes written.
    pub(crate) fn finish(&mut self) -> Result<u64, ArchiveError> {
        self.encoder.finish().map_err(ArchiveError::from)?;
        self.drain()?;
        let crc = self.crc.finalize();
        let isize = (self.bytes_in & 0xFFFF_FFFF) as u32;
        self.file
            .write_all(&crc.to_le_bytes())
            .map_err(ArchiveError::Io)?;
        self.file
            .write_all(&isize.to_le_bytes())
            .map_err(ArchiveError::Io)?;
        self.bytes_out += 8;
        self.file.flush().map_err(ArchiveError::Io)?;
        self.file.get_ref().sync_all().map_err(ArchiveError::Io)?;
        Ok(self.bytes_out)
    }
}

/// Writer for the single-stream gzip format: exactly one source file.
pub struct GzWriter {
    path: PathBuf,
    temp_path: PathBuf,
    codec: Arc<dyn CodecProvider>,
    level: DeflateLevel,
    added: bool,
    pipe: Option<GzipPipe>,
    finished: bool,
    warnings: Vec<String>,
}

impl GzWriter {
    fn create(path: &Path, spec: &CreateSpec, ctx: &CreateCtx) -> Result<Self, ArchiveError> {
        if spec.encrypt.is_some() {
            return Err(ArchiveError::UnsupportedFeature(
                "gzip does not support encryption",
            ));
        }
        match spec.method {
            MethodChoice::Auto | MethodChoice::Specific(Method::Deflate) => {}
            MethodChoice::Specific(Method::Store) => {}
            MethodChoice::Specific(_) => {
                return Err(ArchiveError::UnsupportedFeature(
                    "gzip only uses the deflate method",
                ));
            }
        }
        if let Some(parent) = ctx.temp_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(ArchiveError::Io)?;
        }
        let _ = path;
        let codec = ctx.codec.clone();
        if !codec.caps().can_deflate_encode() {
            return Err(ArchiveError::UnsupportedFeature(
                "deflate encoder is not available in the selected codec mode",
            ));
        }
        Ok(Self {
            path: path.to_path_buf(),
            temp_path: ctx.temp_path.clone(),
            codec,
            level: DeflateLevel::from_compression_level(spec.level),
            added: false,
            pipe: None,
            finished: false,
            warnings: Vec::new(),
        })
    }

    fn open_pipe(&mut self, mtime: Option<u32>) -> Result<(), ArchiveError> {
        if self.pipe.is_some() {
            return Ok(());
        }
        let pipe = GzipPipe::open(&self.temp_path, self.codec.clone(), self.level, mtime)?;
        self.pipe = Some(pipe);
        Ok(())
    }
}

impl ArchiveWriter for GzWriter {
    fn format(&self) -> FormatId {
        FormatId::Gz
    }

    fn add(&mut self, src: AddSource, spec: AddSpec) -> Result<(), ArchiveError> {
        if spec.encryption.is_some() {
            return Err(ArchiveError::UnsupportedFeature(
                "gzip does not support encryption",
            ));
        }
        if let Some(m) = spec.method {
            match m {
                Method::Deflate | Method::Store => {}
                _ => {
                    return Err(ArchiveError::UnsupportedFeature(
                        "gzip only uses the deflate method",
                    ));
                }
            }
        }
        if self.added || self.finished {
            return Err(ArchiveError::UnsupportedFeature(
                "gzip archives hold exactly one entry",
            ));
        }
        let fs_meta = std::fs::metadata(&src.path).map_err(ArchiveError::Io)?;
        if !fs_meta.is_file() {
            return Err(ArchiveError::UnsupportedFeature(
                "gzip can only hold a single regular file",
            ));
        }
        let mtime = spec
            .mtime
            .or_else(|| fs_meta.modified().ok().map(TimeStamp::from_system_time));
        let mtime_u32 = mtime.map(|t| if t.secs < 0 { 0 } else { t.secs as u32 });
        self.open_pipe(mtime_u32)?;
        {
            let pipe = self.pipe.as_mut().expect("gzip output opened");
            let mut input = File::open(&src.path).map_err(ArchiveError::Io)?;
            let mut buf = vec![0u8; CHUNK];
            loop {
                let n = input.read(&mut buf).map_err(ArchiveError::Io)?;
                if n == 0 {
                    break;
                }
                pipe.write(&buf[..n])?;
            }
        }
        self.added = true;
        Ok(())
    }

    fn finish(mut self: Box<Self>) -> Result<WriteSummary, ArchiveError> {
        // Write a valid (empty) gzip member even if no entry was added.
        if self.pipe.is_none() {
            self.open_pipe(None)?;
        }
        let counters = self.pipe.take().expect("gzip output opened").finish()?;
        let bytes_in = counters.bytes_in;
        let bytes_out = counters.bytes_out;
        let _ = &self.path;
        self.finished = true;
        Ok(WriteSummary {
            entries: if self.added { 1 } else { 0 },
            bytes_in,
            bytes_out,
            warnings: std::mem::take(&mut self.warnings),
        })
    }

    fn abort(mut self: Box<Self>) {
        self.pipe = None;
        self.finished = true;
        let _ = std::fs::remove_file(&self.temp_path);
    }
}

macro_rules! stream_factory {
    ($ty:ident, $format:expr, $kind:expr, $magic:expr, $compound:expr, $suffix:expr) => {
        /// Format factory for the stream format.
        #[derive(Debug, Default, Clone, Copy)]
        pub struct $ty;

        impl FormatFactory for $ty {
            fn id(&self) -> FormatId {
                $format
            }

            fn probe(&self, path: &Path, head: &[u8]) -> Option<ProbeScore> {
                probe_stream(path, head, $magic, $compound, $suffix)
            }

            fn open(
                &self,
                path: &Path,
                ctx: &OpenCtx,
            ) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
                Ok(Box::new(StreamArchiveReader::open(
                    path, $format, $kind, ctx,
                )?))
            }

            fn create(
                &self,
                path: &Path,
                spec: &CreateSpec,
                ctx: &CreateCtx,
            ) -> Result<Box<dyn ArchiveWriter>, ArchiveError> {
                if $format == FormatId::Gz {
                    Ok(Box::new(GzWriter::create(path, spec, ctx)?))
                } else {
                    let _ = (path, spec, ctx);
                    Err(ArchiveError::UnsupportedFeature(
                        "this single-stream format is read-only",
                    ))
                }
            }

            fn capabilities(&self) -> FormatCapabilities {
                caps_for($kind)
            }
        }
    };
}

stream_factory!(
    GzFormat,
    FormatId::Gz,
    FrameKind::Gzip,
    &[0x1f, 0x8b],
    &[".tar.gz", ".tgz"],
    ".gz"
);
stream_factory!(
    Bz2Format,
    FormatId::Bz2,
    FrameKind::Bzip2,
    b"BZh",
    &[".tar.bz2", ".tbz", ".tbz2"],
    ".bz2"
);
stream_factory!(
    XzFormat,
    FormatId::Xz,
    FrameKind::Xz,
    &[0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00],
    &[".tar.xz", ".txz"],
    ".xz"
);
stream_factory!(
    ZstdFormat,
    FormatId::Zstd,
    FrameKind::Zstd,
    &[0x28, 0xB5, 0x2F, 0xFD],
    &[".tar.zst", ".tzst"],
    ".zst"
);
stream_factory!(
    Lz4Format,
    FormatId::Lz4,
    FrameKind::Lz4,
    &[0x04, 0x22, 0x4D, 0x18],
    &[],
    ".lz4"
);
