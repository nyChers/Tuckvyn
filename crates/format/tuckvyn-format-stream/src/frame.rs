//! Framed byte-stream decompression (gzip / bzip2 / xz / zstd) built purely on
//! the injected [`CodecProvider`]. The gzip header and trailer (CRC-32 + ISIZE)
//! are parsed and validated here because a codec provider only exposes raw
//! Deflate for gzip.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;

use tuckvyn_codec::{CodecDecoder, CodecError, CodecProvider, Crc32Hasher};
use tuckvyn_core::{ArchiveError, FormatId};

const CHUNK: usize = 32 * 1024;

/// Which outer compression frame wraps a byte stream.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FrameKind {
    Gzip,
    Bzip2,
    Xz,
    Zstd,
}

impl FrameKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gzip => "gzip",
            Self::Bzip2 => "bzip2",
            Self::Xz => "xz",
            Self::Zstd => "zstd",
        }
    }

    /// Frame kind used by a raw single-stream format or a compressed TAR format.
    pub const fn from_format(format: FormatId) -> Option<Self> {
        match format {
            FormatId::Gz | FormatId::TarGz => Some(Self::Gzip),
            FormatId::Bz2 | FormatId::TarBz2 => Some(Self::Bzip2),
            FormatId::Xz | FormatId::TarXz => Some(Self::Xz),
            FormatId::Zstd | FormatId::TarZst => Some(Self::Zstd),
            _ => None,
        }
    }
}

fn corrupt_io(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

fn map_codec(e: CodecError) -> io::Error {
    match e {
        CodecError::Io(e) => e,
        CodecError::Unsupported(m) => io::Error::new(io::ErrorKind::Unsupported, m),
        CodecError::Auth => corrupt_io("codec authentication failed"),
        CodecError::Cancelled => io::Error::new(io::ErrorKind::Interrupted, "cancelled"),
        CodecError::Internal(m) => io::Error::other(m),
        CodecError::Corrupt(m) => corrupt_io(m),
    }
}

/// Read `buf.len()` bytes or produce a corrupt error.
fn read_full<R: Read>(r: &mut R, buf: &mut [u8]) -> Result<(), ArchiveError> {
    r.read_exact(buf)
        .map_err(|e| ArchiveError::corrupt(format!("truncated stream: {e}")))
}

/// A decompressed byte stream on top of one framed compressed file.
///
/// Only a single frame/member is supported (concatenated gzip members or
/// trailing garbage are not decoded; the gzip trailer of the first member is
/// validated instead).
pub struct FrameReader {
    file: File,
    kind: FrameKind,
    dec: Option<CodecDecoder>,
    remaining: u64,
    pending: VecDeque<u8>,
    input_done: bool,
    eof: bool,
    failed: bool,
    // gzip trailer validation
    crc: Option<Box<dyn Crc32Hasher>>,
    size: u64,
    trailer_crc: u32,
    trailer_isize: u32,
    validated: bool,
    /// MTIME field of the gzip header when present and non-zero (Unix seconds).
    pub gzip_mtime: Option<u32>,
    /// Trailer CRC-32 of a gzip stream (available before decompression).
    pub gzip_crc32: Option<u32>,
}

impl FrameReader {
    /// Open `path` and prepare to decompress `kind` bytes.
    pub fn open(
        path: &Path,
        kind: FrameKind,
        codec: Arc<dyn CodecProvider>,
    ) -> Result<Self, ArchiveError> {
        let mut file = File::open(path).map_err(ArchiveError::Io)?;
        let file_len = file.metadata().map_err(ArchiveError::Io)?.len();
        let remaining;
        let dec;
        let mut crc = None;
        let mut trailer_crc = 0u32;
        let mut trailer_isize = 0u32;
        let mut gzip_mtime = None;
        let mut gzip_crc32 = None;

        match kind {
            FrameKind::Gzip => {
                let mut header = [0u8; 10];
                read_full(&mut file, &mut header)?;
                if header[0] != 0x1f || header[1] != 0x8b {
                    return Err(ArchiveError::corrupt("invalid gzip magic"));
                }
                if header[2] != 8 {
                    return Err(ArchiveError::UnsupportedFeature(
                        "gzip compression method other than deflate",
                    ));
                }
                let flags = header[3];
                if flags & 0xE0 != 0 {
                    return Err(ArchiveError::corrupt("reserved gzip header flags set"));
                }
                let mtime = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
                if mtime != 0 {
                    gzip_mtime = Some(mtime);
                }
                if flags & 0x04 != 0 {
                    // FEXTRA
                    let mut l = [0u8; 2];
                    read_full(&mut file, &mut l)?;
                    let xlen = u16::from_le_bytes(l) as u64;
                    if xlen > file_len {
                        return Err(ArchiveError::corrupt("gzip FEXTRA length exceeds file"));
                    }
                    skip_file(&mut file, xlen)?;
                }
                if flags & 0x08 != 0 {
                    skip_cstr(&mut file)?;
                }
                if flags & 0x10 != 0 {
                    skip_cstr(&mut file)?;
                }
                if flags & 0x02 != 0 {
                    let mut h = [0u8; 2];
                    read_full(&mut file, &mut h)?;
                }
                let data_start = file.stream_position().map_err(ArchiveError::Io)?;
                if file_len < data_start + 8 {
                    return Err(ArchiveError::corrupt(
                        "gzip stream is truncated (no trailer)",
                    ));
                }
                let data_end = file_len - 8;
                file.seek(SeekFrom::Start(data_end))
                    .map_err(ArchiveError::Io)?;
                let mut trailer = [0u8; 8];
                read_full(&mut file, &mut trailer)?;
                trailer_crc = u32::from_le_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]);
                trailer_isize =
                    u32::from_le_bytes([trailer[4], trailer[5], trailer[6], trailer[7]]);
                gzip_crc32 = Some(trailer_crc);
                file.seek(SeekFrom::Start(data_start))
                    .map_err(ArchiveError::Io)?;
                remaining = data_end - data_start;
                dec = Some(codec.deflate_decoder().map_err(ArchiveError::from)?);
                crc = Some(codec.checksum().crc32_new());
            }
            FrameKind::Bzip2 => {
                remaining = file_len;
                dec = Some(codec.bzip2_decoder().map_err(ArchiveError::from)?);
            }
            FrameKind::Xz => {
                remaining = file_len;
                dec = Some(codec.xz_decoder().map_err(ArchiveError::from)?);
            }
            FrameKind::Zstd => {
                remaining = file_len;
                dec = Some(codec.zstd_decoder().map_err(ArchiveError::from)?);
            }
        }

        Ok(Self {
            file,
            kind,
            dec,
            remaining,
            pending: VecDeque::new(),
            input_done: false,
            eof: false,
            failed: false,
            crc,
            size: 0,
            trailer_crc,
            trailer_isize,
            validated: false,
            gzip_mtime,
            gzip_crc32,
        })
    }

    pub fn kind(&self) -> FrameKind {
        self.kind
    }

    /// Whether the last error was a data-integrity failure rather than plain IO.
    pub fn is_corrupt(&self) -> bool {
        self.failed
    }

    fn drain_decoder(&mut self) -> io::Result<()> {
        let mut tmp = [0u8; CHUNK];
        let dec = self
            .dec
            .as_mut()
            .ok_or_else(|| corrupt_io("decoder already released"))?;
        loop {
            match dec.read(&mut tmp) {
                Ok(0) => return Ok(()),
                Ok(n) => {
                    if let Some(h) = self.crc.as_mut() {
                        h.update(&tmp[..n]);
                    }
                    self.size += n as u64;
                    self.pending.extend(&tmp[..n]);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    self.failed = true;
                    return Err(e);
                }
            }
        }
    }

    fn validate(&mut self) -> io::Result<()> {
        if self.validated || self.kind != FrameKind::Gzip {
            self.validated = true;
            return Ok(());
        }
        self.validated = true;
        let crc = self.crc.as_ref().map(|h| h.finalize()).unwrap_or(0);
        if crc != self.trailer_crc {
            self.failed = true;
            return Err(corrupt_io(format!(
                "gzip CRC-32 mismatch: computed {crc:#010x}, trailer {:#010x}",
                self.trailer_crc
            )));
        }
        if (self.size & 0xFFFF_FFFF) as u32 != self.trailer_isize {
            self.failed = true;
            return Err(corrupt_io(format!(
                "gzip ISIZE mismatch: decompressed {} bytes, trailer {}",
                self.size, self.trailer_isize
            )));
        }
        Ok(())
    }

    fn fill(&mut self) -> io::Result<()> {
        if self.failed {
            return Err(corrupt_io("stream is unusable after a failed read"));
        }
        loop {
            if !self.pending.is_empty() {
                return Ok(());
            }
            if self.eof {
                return Ok(());
            }
            if !self.input_done {
                if self.remaining > 0 {
                    let want = self.remaining.min(CHUNK as u64) as usize;
                    let mut buf = vec![0u8; want];
                    let n = self.file.read(&mut buf).inspect_err(|_e| {
                        self.failed = true;
                    })?;
                    if n == 0 {
                        self.failed = true;
                        return Err(corrupt_io(
                            "compressed stream ended before its declared size",
                        ));
                    }
                    self.remaining -= n as u64;
                    let dec = self.dec.as_mut().expect("decoder present until finish");
                    if let Err(e) = dec.write_all(&buf[..n]) {
                        self.failed = true;
                        return Err(e);
                    }
                    self.drain_decoder()?;
                } else {
                    let res = {
                        let dec = self.dec.as_mut().expect("decoder present until finish");
                        dec.finish()
                    };
                    if let Err(e) = res {
                        self.failed = true;
                        return Err(map_codec(e));
                    }
                    self.input_done = true;
                    self.drain_decoder()?;
                    if self.pending.is_empty() {
                        // Nothing more can ever be produced.
                        self.dec = None;
                        self.validate()?;
                        self.eof = true;
                        return Ok(());
                    }
                }
            } else {
                if self.pending.is_empty() {
                    self.dec = None;
                    self.validate()?;
                    self.eof = true;
                    return Ok(());
                }
                return Ok(());
            }
        }
    }
}

impl Read for FrameReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.pending.is_empty() {
            self.fill()?;
        }
        let mut n = 0;
        while n < buf.len() {
            match self.pending.pop_front() {
                Some(b) => {
                    buf[n] = b;
                    n += 1;
                }
                None => break,
            }
        }
        Ok(n)
    }
}

fn skip_file(file: &mut File, mut n: u64) -> Result<(), ArchiveError> {
    let pos = file.stream_position().map_err(ArchiveError::Io)?;
    let len = file.metadata().map_err(ArchiveError::Io)?.len();
    if n > len.saturating_sub(pos) {
        return Err(ArchiveError::corrupt(
            "gzip header field exceeds file length",
        ));
    }
    // `n` is bounded by the file length; seek directly.
    file.seek(SeekFrom::Current(n as i64))
        .map_err(ArchiveError::Io)?;
    n = 0;
    let _ = n;
    Ok(())
}

fn skip_cstr(file: &mut File) -> Result<(), ArchiveError> {
    let mut b = [0u8; 1];
    let mut len = 0u64;
    loop {
        file.read_exact(&mut b)
            .map_err(|e| ArchiveError::corrupt(format!("truncated gzip header: {e}")))?;
        len += 1;
        if b[0] == 0 {
            return Ok(());
        }
        if len > 1024 * 1024 {
            return Err(ArchiveError::corrupt(
                "gzip header string is unreasonably long",
            ));
        }
    }
}
