//! Framed byte-stream decompression (gzip / bzip2 / xz / zstd / lz4) built
//! purely on the injected [`CodecProvider`]. The gzip header and trailer
//! (CRC-32 + ISIZE) are parsed and validated here because a codec provider
//! only exposes raw Deflate for gzip. For LZ4 frames only the leading magic is
//! validated here; the frame header checksum, blocks and content checksum are
//! validated by the codec provider's frame decoder.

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
    Lz4,
}

impl FrameKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gzip => "gzip",
            Self::Bzip2 => "bzip2",
            Self::Xz => "xz",
            Self::Zstd => "zstd",
            Self::Lz4 => "lz4",
        }
    }

    /// Frame kind used by a raw single-stream format or a compressed TAR format.
    pub const fn from_format(format: FormatId) -> Option<Self> {
        match format {
            FormatId::Gz | FormatId::TarGz => Some(Self::Gzip),
            FormatId::Bz2 | FormatId::TarBz2 => Some(Self::Bzip2),
            FormatId::Xz | FormatId::TarXz => Some(Self::Xz),
            FormatId::Zstd | FormatId::TarZst => Some(Self::Zstd),
            FormatId::Lz4 => Some(Self::Lz4),
            _ => None,
        }
    }
}

/// Magic number of a standard LZ4 frame (little-endian `0x184D2204`).
const LZ4_FRAME_MAGIC: [u8; 4] = [0x04, 0x22, 0x4D, 0x18];
/// Magic number of the obsolete LZ4 legacy frame (`0x184C2102`).
const LZ4_LEGACY_MAGIC: [u8; 4] = [0x02, 0x21, 0x4C, 0x18];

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

/// XXH32 (seed-configurable), the checksum used by the LZ4 frame header.
/// Only the first 14 bytes of a header are hashed, but the full algorithm is
/// implemented so the function is a faithful XXH32.
fn xxh32(data: &[u8], seed: u32) -> u32 {
    const PRIME1: u32 = 0x9E37_79B1;
    const PRIME2: u32 = 0x85EB_CA77;
    const PRIME3: u32 = 0xC2B2_AE3D;
    const PRIME4: u32 = 0x27D4_EB2F;
    const PRIME5: u32 = 0x1656_67B1;

    fn round(acc: u32, lane: u32) -> u32 {
        acc.wrapping_add(lane.wrapping_mul(PRIME2))
            .rotate_left(13)
            .wrapping_mul(PRIME1)
    }
    fn lane(bytes: &[u8]) -> u32 {
        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    }

    let len = data.len();
    let mut i = 0;
    let mut h: u32;
    if len >= 16 {
        let mut v1 = seed.wrapping_add(PRIME1).wrapping_add(PRIME2);
        let mut v2 = seed.wrapping_add(PRIME2);
        let mut v3 = seed;
        let mut v4 = seed.wrapping_sub(PRIME1);
        while i + 16 <= len {
            v1 = round(v1, lane(&data[i..i + 4]));
            v2 = round(v2, lane(&data[i + 4..i + 8]));
            v3 = round(v3, lane(&data[i + 8..i + 12]));
            v4 = round(v4, lane(&data[i + 12..i + 16]));
            i += 16;
        }
        h = v1
            .rotate_left(1)
            .wrapping_add(v2.rotate_left(7))
            .wrapping_add(v3.rotate_left(12))
            .wrapping_add(v4.rotate_left(18));
    } else {
        h = seed.wrapping_add(PRIME5);
    }
    h = h.wrapping_add(len as u32);
    while i + 4 <= len {
        h = h
            .wrapping_add(lane(&data[i..i + 4]).wrapping_mul(PRIME3))
            .rotate_left(17)
            .wrapping_mul(PRIME4);
        i += 4;
    }
    while i < len {
        h = h
            .wrapping_add(u32::from(data[i]).wrapping_mul(PRIME5))
            .rotate_left(11)
            .wrapping_mul(PRIME1);
        i += 1;
    }
    h ^= h >> 15;
    h = h.wrapping_mul(PRIME2);
    h ^= h >> 13;
    h = h.wrapping_mul(PRIME3);
    h ^= h >> 16;
    h
}

/// Validate the leading LZ4 frame header eagerly: magic, FC/BD descriptor,
/// optional content size / dictionary id, and the one-byte header checksum.
/// This way `list`/`info` reject a damaged frame header immediately instead
/// of advertising an entry that can never be decoded. Skippable frames before
/// the first real frame are skipped; a stream made only of skippable frames is
/// accepted here and decodes to no content through the codec provider.
fn validate_lz4_header(file: &mut File, file_len: u64) -> Result<(), ArchiveError> {
    loop {
        // A stream made only of skippable frames ends cleanly at EOF, but a
        // zero-byte file contains no frame at all and is corrupt.
        let pos = file.stream_position().map_err(ArchiveError::Io)?;
        if pos >= file_len {
            if pos == 0 {
                return Err(ArchiveError::corrupt("lz4 stream contains no frame"));
            }
            return Ok(());
        }
        let mut magic = [0u8; 4];
        read_full(file, &mut magic)?;
        if magic == LZ4_LEGACY_MAGIC {
            return Err(ArchiveError::UnsupportedFeature(
                "LZ4 legacy frame format is not supported",
            ));
        }
        let magic_value = u32::from_le_bytes(magic);
        if (0x184D_2A50..=0x184D_2A5F).contains(&magic_value) {
            // Skippable frame: magic + 32-bit little-endian payload size + data.
            let mut size = [0u8; 4];
            read_full(file, &mut size)?;
            let size = u64::from(u32::from_le_bytes(size));
            let pos = file.stream_position().map_err(ArchiveError::Io)?;
            if size > file_len.saturating_sub(pos) {
                return Err(ArchiveError::corrupt("lz4 skippable frame is truncated"));
            }
            file.seek(SeekFrom::Current(size as i64))
                .map_err(ArchiveError::Io)?;
            continue;
        }
        if magic != LZ4_FRAME_MAGIC {
            return Err(ArchiveError::corrupt("invalid lz4 frame magic"));
        }
        // FC (FLG) and BD descriptor bytes.
        let mut fixed = [0u8; 2];
        read_full(file, &mut fixed)?;
        let (flg, bd) = (fixed[0], fixed[1]);
        if flg >> 6 != 1 {
            return Err(ArchiveError::corrupt("unsupported lz4 frame version"));
        }
        if flg & 0x02 != 0 || bd & 0x8F != 0 {
            return Err(ArchiveError::corrupt("reserved lz4 frame header bits set"));
        }
        if !(4..=7).contains(&((bd >> 4) & 0x07)) {
            return Err(ArchiveError::corrupt("unsupported lz4 block maximum size"));
        }
        // Descriptor bytes covered by the header checksum: FLG, BD, optional
        // content size (8 bytes) and dictionary id (4 bytes).
        let mut descriptor = [0u8; 14];
        descriptor[0] = flg;
        descriptor[1] = bd;
        let descriptor_len =
            2 + if flg & 0x08 != 0 { 8 } else { 0 } + if flg & 0x01 != 0 { 4 } else { 0 };
        read_full(file, &mut descriptor[2..descriptor_len])?;
        let mut checksum = [0u8; 1];
        read_full(file, &mut checksum)?;
        let expected = (xxh32(&descriptor[..descriptor_len], 0) >> 8) as u8;
        if expected != checksum[0] {
            return Err(ArchiveError::corrupt(format!(
                "lz4 frame header checksum mismatch: computed {expected:#04x}, header {:#04x}",
                checksum[0]
            )));
        }
        if flg & 0x01 != 0 {
            return Err(ArchiveError::UnsupportedFeature(
                "LZ4 frames that require an external dictionary are not supported",
            ));
        }
        return Ok(());
    }
}

/// A decompressed byte stream on top of one framed compressed file.
///
/// Only a single gzip member is supported (concatenated gzip members or
/// trailing garbage are not decoded; the gzip trailer of the first member is
/// validated instead). LZ4 streams decode every concatenated frame and skip
/// skippable frames, while trailing bytes that are not a frame are corruption.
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
            FrameKind::Lz4 => {
                validate_lz4_header(&mut file, file_len)?;
                file.seek(SeekFrom::Start(0)).map_err(ArchiveError::Io)?;
                remaining = file_len;
                dec = Some(codec.lz4_frame_decoder().map_err(ArchiveError::from)?);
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
#[cfg(test)]
mod tests {
    use super::xxh32;

    #[test]
    fn xxh32_matches_reference_vectors() {
        assert_eq!(xxh32(b"", 0), 0x02CC_5D05);
        assert_eq!(xxh32(b"a", 0), 0x550D_7456);
        assert_eq!(xxh32(b"abc", 0), 0x32D1_53FF);
        assert_eq!(
            xxh32(b"Nobody inspects the spammish repetition", 0),
            0xE229_3B2F
        );
    }
}
