//! Sequential TAR / compressed-TAR reader.
//!
//! The archive is parsed once at open time: every header block is read in
//! order and the payload offsets are recorded. Plain TAR archives are seekable
//! per entry; compressed TAR archives are re-decompressed from the start and
//! skipped to the requested entry (the same approach as `tar -x`).

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tuckvyn_codec::CodecProvider;
use tuckvyn_core::{
    ArchPath, ArchiveError, ArchiveReader, EntryId, EntryKind, EntryMeta, EntryStream,
    FormatCapabilities, FormatId, NameDetector, NameEncoding, NameEncodingSource, TestSink,
    TimeStamp,
};
use tuckvyn_format_stream::{FrameKind, FrameReader};

use crate::name::{
    decode_detected, decode_fallback, decode_manual, decode_spec_utf8, feeds_detection,
};
use crate::{TAR_CAPS, TARGZ_CAPS, parse_octal_loose};

const BLOCK: usize = 512;
const CHUNK: usize = 64 * 1024;
/// Upper bound for metadata records (long names, PAX data) we are willing to
/// buffer.
const MAX_META: u64 = 1024 * 1024;

// ---------------------------------------------------------------------------
// Input: plain file or decompressed frame
// ---------------------------------------------------------------------------

enum TarInput {
    Plain(File),
    Frame(FrameReader),
}

impl TarInput {
    fn open(
        path: &Path,
        format: FormatId,
        codec: Arc<dyn CodecProvider>,
    ) -> Result<Self, ArchiveError> {
        match FrameKind::from_format(format) {
            Some(kind) => Ok(Self::Frame(FrameReader::open(path, kind, codec)?)),
            None => Ok(Self::Plain(File::open(path)?)),
        }
    }

    /// Read exactly `buf.len()` bytes; `Ok(false)` only when the stream is at
    /// EOF before the first byte. A partial block is a truncated stream.
    fn read_full_or_eof(&mut self, buf: &mut [u8]) -> io::Result<bool> {
        let mut filled = 0;
        while filled < buf.len() {
            match self.read(&mut buf[filled..]) {
                Ok(0) => {
                    if filled == 0 {
                        return Ok(false);
                    }
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "truncated tar stream",
                    ));
                }
                Ok(n) => filled += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(true)
    }

    fn read_block(&mut self) -> Result<Option<[u8; BLOCK]>, ArchiveError> {
        let mut block = [0u8; BLOCK];
        match self.read_full_or_eof(&mut block) {
            Ok(true) => Ok(Some(block)),
            Ok(false) => Ok(None),
            Err(e) => Err(classify_io(e)),
        }
    }

    fn skip(&mut self, mut n: u64) -> io::Result<()> {
        if let Self::Plain(f) = self {
            f.seek(SeekFrom::Current(n as i64))?;
            return Ok(());
        }
        let mut buf = [0u8; 8192];
        while n > 0 {
            let want = (n as usize).min(buf.len());
            match self.read(&mut buf[..want]) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "truncated tar stream",
                    ));
                }
                Ok(k) => n -= k as u64,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    fn read_exact_meta(&mut self, buf: &mut [u8]) -> Result<(), ArchiveError> {
        let mut filled = 0;
        while filled < buf.len() {
            match self.read(&mut buf[filled..]) {
                Ok(0) => {
                    return Err(ArchiveError::corrupt("truncated tar metadata record"));
                }
                Ok(n) => filled += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(classify_io(e)),
            }
        }
        Ok(())
    }
}

impl Read for TarInput {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(f) => f.read(buf),
            Self::Frame(r) => r.read(buf),
        }
    }
}

fn classify_io(e: io::Error) -> ArchiveError {
    match e.kind() {
        io::ErrorKind::Interrupted => ArchiveError::Cancelled,
        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => {
            ArchiveError::corrupt(e.to_string())
        }
        _ => ArchiveError::Io(e),
    }
}

fn pad512(n: u64) -> u64 {
    n.div_ceil(BLOCK as u64) * BLOCK as u64
}

// ---------------------------------------------------------------------------
// Header field parsing
// ---------------------------------------------------------------------------

fn cstr(field: &[u8]) -> Vec<u8> {
    match field.iter().position(|&b| b == 0) {
        Some(end) => field[..end].to_vec(),
        None => field.to_vec(),
    }
}

/// Parse an old-style octal numeric field or a GNU base-256 field.
fn parse_num(field: &[u8]) -> Result<i64, ArchiveError> {
    if field.is_empty() {
        return Ok(0);
    }
    if field[0] & 0x80 != 0 {
        let mut v: i128 = (field[0] & 0x7f) as i128;
        for &b in &field[1..] {
            v = (v << 8) | b as i128;
        }
        let bits = (field.len() as u32) * 8 - 1;
        if field[0] & 0x40 != 0 {
            v -= 1i128 << bits;
        }
        if v > i64::MAX as i128 || v < i64::MIN as i128 {
            return Err(ArchiveError::corrupt("tar: numeric field out of range"));
        }
        return Ok(v as i64);
    }
    match parse_octal_loose(field) {
        Some(v) => Ok(v.min(i64::MAX as u64) as i64),
        None => Err(ArchiveError::corrupt("tar: invalid octal field")),
    }
}

// ---------------------------------------------------------------------------
// PAX records
// ---------------------------------------------------------------------------

#[derive(Default)]
struct PaxOverrides {
    path: Option<Vec<u8>>,
    linkpath: Option<Vec<u8>>,
    size: Option<u64>,
    mtime: Option<TimeStamp>,
    sparse: bool,
}

fn parse_pax_time(s: &str) -> Result<TimeStamp, ArchiveError> {
    let s = s.trim();
    let (negative, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let (secs_part, frac_part) = match body.split_once('.') {
        Some((a, b)) => (a, b),
        None => (body, ""),
    };
    if secs_part.is_empty() || !secs_part.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ArchiveError::corrupt(format!("pax: invalid mtime {s:?}")));
    }
    let mut secs: i64 = secs_part
        .parse()
        .map_err(|_| ArchiveError::corrupt(format!("pax: invalid mtime {s:?}")))?;
    let mut nanos: u32 = 0;
    if !frac_part.is_empty() {
        if !frac_part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ArchiveError::corrupt(format!("pax: invalid mtime {s:?}")));
        }
        let mut scale = 100_000_000u32;
        for ch in frac_part.bytes().take(9) {
            nanos += (ch - b'0') as u32 * scale;
            scale /= 10;
        }
    }
    if negative {
        secs = -secs;
        if nanos > 0 {
            secs -= 1;
            nanos = 1_000_000_000 - nanos;
        }
    }
    Ok(TimeStamp::new(secs, nanos))
}

fn parse_pax(data: &[u8], out: &mut PaxOverrides, global: bool) -> Result<(), ArchiveError> {
    let mut pos = 0usize;
    while pos < data.len() {
        if data[pos..].iter().all(|&b| b == 0) {
            break;
        }
        let rest = &data[pos..];
        let sp = rest
            .iter()
            .position(|&b| b == b' ')
            .ok_or_else(|| ArchiveError::corrupt("pax: record without a length"))?;
        let len: usize = std::str::from_utf8(&rest[..sp])
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .ok_or_else(|| ArchiveError::corrupt("pax: invalid record length"))?;
        if len < sp + 3 || len > rest.len() {
            return Err(ArchiveError::corrupt("pax: record length out of range"));
        }
        let mut rec = &rest[sp + 1..len];
        if rec.last() == Some(&b'\n') {
            rec = &rec[..rec.len() - 1];
        }
        let eq = rec
            .iter()
            .position(|&b| b == b'=')
            .ok_or_else(|| ArchiveError::corrupt("pax: record without '='"))?;
        let key = std::str::from_utf8(&rec[..eq])
            .map_err(|_| ArchiveError::corrupt("pax: key is not UTF-8"))?;
        let value = &rec[eq + 1..];
        pos += len;
        match key {
            "path" if !global => out.path = Some(value.to_vec()),
            "linkpath" if !global => out.linkpath = Some(value.to_vec()),
            "size" if !global => {
                let s = std::str::from_utf8(value)
                    .map_err(|_| ArchiveError::corrupt("pax: size is not UTF-8"))?;
                out.size = Some(
                    s.trim()
                        .parse::<u64>()
                        .map_err(|_| ArchiveError::corrupt("pax: invalid size"))?,
                );
            }
            "mtime" => {
                let s = std::str::from_utf8(value)
                    .map_err(|_| ArchiveError::corrupt("pax: mtime is not UTF-8"))?;
                out.mtime = Some(parse_pax_time(s)?);
            }
            k if k.starts_with("GNU.sparse") => out.sparse = true,
            _ => {}
        }
    }
    Ok(())
}

fn trim_trailing_nuls(mut v: Vec<u8>) -> Vec<u8> {
    while v.last() == Some(&0) {
        v.pop();
    }
    v
}

fn method_of(format: FormatId) -> &'static str {
    match format {
        FormatId::TarGz => "deflate",
        FormatId::TarBz2 => "bzip2",
        FormatId::TarXz => "xz",
        FormatId::TarZst => "zstd",
        _ => "store",
    }
}

// ---------------------------------------------------------------------------
// Reader
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct TarEntry {
    meta: EntryMeta,
    data_offset: u64,
    /// Declared payload size in the archive (header or PAX size).
    size: u64,
}

/// A parsed header whose names are still raw bytes: TAR names can only be
/// decoded after the whole archive has been scanned for automatic detection.
struct PendingEntry {
    id: EntryId,
    name: Vec<u8>,
    name_spec_utf8: bool,
    link: Vec<u8>,
    link_spec_utf8: bool,
    typeflag: u8,
    data_offset: u64,
    entry_size: u64,
    mtime: TimeStamp,
    mode: i64,
}

impl PendingEntry {
    fn has_link(&self) -> bool {
        matches!(self.typeflag, b'1' | b'2')
    }
}

pub struct TarArchiveReader {
    path: PathBuf,
    format: FormatId,
    codec: Arc<dyn CodecProvider>,
    entries: Vec<TarEntry>,
    caps: FormatCapabilities,
}

impl TarArchiveReader {
    pub(crate) fn open(
        path: &Path,
        format: FormatId,
        codec: Arc<dyn CodecProvider>,
        hint: Option<NameEncoding>,
    ) -> Result<Self, ArchiveError> {
        let mut input = TarInput::open(path, format, Arc::clone(&codec))?;
        let mut pending: Vec<PendingEntry> = Vec::new();
        let mut offset: u64 = 0;
        let mut pending_long_name: Option<Vec<u8>> = None;
        let mut pending_long_link: Option<Vec<u8>> = None;
        let mut entry_pax = PaxOverrides::default();
        let mut global_pax = PaxOverrides::default();

        while let Some(block) = input.read_block()? {
            if block.iter().all(|&b| b == 0) {
                break;
            }
            // Checksum: the field itself is summed as spaces.
            let stored = parse_octal_loose(&block[148..156]).ok_or_else(|| {
                ArchiveError::corrupt(format!("tar: bad checksum field at offset {offset}"))
            })?;
            let mut unsigned = 0u64;
            let mut signed = 0i64;
            for (i, &b) in block.iter().enumerate() {
                let v = if (148..156).contains(&i) { b' ' } else { b };
                unsigned += v as u64;
                signed += (v as i8) as i64;
            }
            if stored != unsigned && stored as i64 != signed {
                return Err(ArchiveError::corrupt(format!(
                    "tar: header checksum mismatch at offset {offset}"
                )));
            }

            let name_raw = cstr(&block[0..100]);
            let mode = parse_num(&block[100..108])?;
            let size_raw = parse_num(&block[124..136])?;
            let mtime_raw = parse_num(&block[136..148])?;
            let typeflag = block[156];
            let link_raw = cstr(&block[157..257]);
            let prefix_raw = if &block[257..262] == b"ustar" {
                cstr(&block[345..500])
            } else {
                Vec::new()
            };
            if size_raw < 0 {
                return Err(ArchiveError::corrupt("tar: negative entry size"));
            }
            let size = size_raw as u64;
            let data_offset = offset + BLOCK as u64;

            // Metadata records that precede the next real entry.
            match typeflag {
                b'L' | b'K' | b'x' | b'g' => {
                    if size > MAX_META {
                        return Err(ArchiveError::corrupt(
                            "tar: metadata record exceeds the size limit",
                        ));
                    }
                    let mut data = vec![0u8; size as usize];
                    input.read_exact_meta(&mut data)?;
                    let padded = pad512(size);
                    input.skip(padded - size).map_err(classify_io)?;
                    match typeflag {
                        b'L' => pending_long_name = Some(trim_trailing_nuls(data)),
                        b'K' => pending_long_link = Some(trim_trailing_nuls(data)),
                        b'x' => parse_pax(&data, &mut entry_pax, false)?,
                        _ => parse_pax(&data, &mut global_pax, true)?,
                    }
                    offset = data_offset + padded;
                    continue;
                }
                _ => {}
            }

            if entry_pax.sparse || global_pax.sparse || typeflag == b'S' {
                return Err(ArchiveError::UnsupportedFeature("GNU sparse tar entries"));
            }

            // Apply overrides: PAX path > GNU long name > ustar prefix/name.
            let baseline = if prefix_raw.is_empty() {
                name_raw
            } else {
                let mut v = prefix_raw;
                v.push(b'/');
                v.extend_from_slice(&name_raw);
                v
            };
            let (name_bytes, name_spec_utf8) = if let Some(path) = entry_pax.path.take() {
                (path, true)
            } else if let Some(long) = pending_long_name.take() {
                (long, false)
            } else {
                (baseline, false)
            };
            let (link_bytes, link_spec_utf8) = if let Some(link) = entry_pax.linkpath.take() {
                (link, true)
            } else if let Some(long) = pending_long_link.take() {
                (long, false)
            } else {
                (link_raw, false)
            };
            let entry_size = entry_pax.size.take().unwrap_or(size);
            let mtime = entry_pax
                .mtime
                .take()
                .or(global_pax.mtime)
                .unwrap_or_else(|| TimeStamp::new(mtime_raw, 0));
            entry_pax = PaxOverrides::default();
            let padded = pad512(entry_size);

            pending.push(PendingEntry {
                id: EntryId(pending.len() as u64),
                name: name_bytes,
                name_spec_utf8,
                link: link_bytes,
                link_spec_utf8,
                typeflag,
                data_offset,
                entry_size,
                mtime,
                mode,
            });

            input.skip(padded).map_err(classify_io)?;
            offset = data_offset + padded;
        }

        // One archive-level guess from every unmarked legacy name and link
        // target; a manual override disables automatic guessing entirely.
        let detected = if hint.is_some() {
            None
        } else {
            let mut detector = NameDetector::new();
            for entry in &pending {
                if feeds_detection(&entry.name, entry.name_spec_utf8) {
                    detector.feed(&entry.name);
                }
                if entry.has_link() && feeds_detection(&entry.link, entry.link_spec_utf8) {
                    detector.feed(&entry.link);
                }
            }
            detector.detect()
        };
        let detected = detected.as_ref();

        let entries: Vec<TarEntry> = pending
            .into_iter()
            .map(|entry| {
                let decode = |raw: &[u8], spec_utf8: bool| -> ArchPath {
                    if spec_utf8 {
                        return decode_spec_utf8(raw);
                    }
                    if let Some(encoding) = hint
                        && let Some(arch) = decode_manual(raw, encoding)
                    {
                        return arch;
                    }
                    if let Ok(text) = std::str::from_utf8(raw) {
                        return ArchPath::from_raw(
                            raw.to_vec(),
                            text.to_string(),
                            NameEncoding::Utf8,
                            NameEncodingSource::ValidUtf8,
                        );
                    }
                    if let Some(guess) = detected
                        && let Some(arch) = decode_detected(raw, guess.name, guess.confidence)
                    {
                        return arch;
                    }
                    decode_fallback(raw)
                };
                let path_decoded = decode(&entry.name, entry.name_spec_utf8);
                let kind = match entry.typeflag {
                    b'0' | 0 | b'7' => EntryKind::File,
                    b'5' => EntryKind::Dir,
                    b'2' => EntryKind::Symlink {
                        target: decode(&entry.link, entry.link_spec_utf8),
                    },
                    b'1' => EntryKind::Hardlink {
                        target: decode(&entry.link, entry.link_spec_utf8),
                    },
                    _ => EntryKind::Other,
                };
                let has_payload = matches!(kind, EntryKind::File | EntryKind::Other);
                let mut meta = EntryMeta::new(entry.id, path_decoded, kind);
                meta.size = Some(if has_payload { entry.entry_size } else { 0 });
                meta.mtime = Some(entry.mtime);
                meta.method = Some(method_of(format).to_string());
                meta.attributes.unix_mode = Some((entry.mode & 0o7777) as u32);
                TarEntry {
                    meta,
                    data_offset: entry.data_offset,
                    size: entry.entry_size,
                }
            })
            .collect();

        let caps = match format {
            FormatId::Tar => TAR_CAPS,
            FormatId::TarGz => TARGZ_CAPS,
            FormatId::TarBz2 => FormatCapabilities::read_only(&[tuckvyn_core::Method::Bzip2]),
            FormatId::TarXz => FormatCapabilities::read_only(&[tuckvyn_core::Method::Xz]),
            FormatId::TarZst => FormatCapabilities::read_only(&[tuckvyn_core::Method::Zstd]),
            _ => FormatCapabilities::NONE,
        };
        Ok(Self {
            path: path.to_path_buf(),
            format,
            codec,
            entries,
            caps,
        })
    }

    fn entry_at(&self, id: EntryId) -> Result<&TarEntry, ArchiveError> {
        self.entries.get(id.0 as usize).ok_or_else(|| {
            ArchiveError::Io(io::Error::new(
                io::ErrorKind::NotFound,
                "entry index out of range",
            ))
        })
    }

    /// Validate the integrity of the compressed frame(s) by draining a fresh
    /// decompressor to the end (gzip CRC/ISIZE, bzip2/xz/zstd checksums).
    fn drain_frame(&self) -> Result<(), ArchiveError> {
        let Some(kind) = FrameKind::from_format(self.format) else {
            return Ok(());
        };
        let mut reader = FrameReader::open(&self.path, kind, Arc::clone(&self.codec))?;
        let mut buf = vec![0u8; CHUNK];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => return Ok(()),
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(classify_io(e)),
            }
        }
    }
}

impl ArchiveReader for TarArchiveReader {
    fn format(&self) -> FormatId {
        self.format
    }

    fn capabilities(&self) -> FormatCapabilities {
        self.caps
    }

    fn len(&self) -> u64 {
        self.entries.len() as u64
    }

    fn entry(&self, id: EntryId) -> Result<EntryMeta, ArchiveError> {
        Ok(self.entry_at(id)?.meta.clone())
    }

    fn iter_entries(&mut self) -> Box<dyn Iterator<Item = Result<EntryMeta, ArchiveError>> + '_> {
        Box::new(self.entries.iter().map(|e| Ok(e.meta.clone())))
    }

    fn open_entry(&mut self, id: EntryId) -> Result<Box<dyn EntryStream + '_>, ArchiveError> {
        let ent = self.entry_at(id)?.clone();
        let mut input = TarInput::open(&self.path, self.format, Arc::clone(&self.codec))?;
        if ent.data_offset > 0 {
            input.skip(ent.data_offset).map_err(classify_io)?;
        }
        let remaining = if matches!(ent.meta.kind, EntryKind::File | EntryKind::Other) {
            ent.size
        } else {
            0
        };
        Ok(Box::new(TarEntryStream {
            input,
            meta: ent.meta,
            remaining,
            failed: false,
        }))
    }

    fn test(&mut self, sink: &mut dyn TestSink) -> Result<(), ArchiveError> {
        let ids: Vec<EntryId> = self.entries.iter().map(|e| e.meta.id).collect();
        for id in ids {
            if sink.is_cancelled() {
                return Err(ArchiveError::Cancelled);
            }
            let meta = self.entry(id)?;
            sink.on_entry_start(&meta);
            if sink.is_cancelled() {
                return Err(ArchiveError::Cancelled);
            }
            let result = (|| -> Result<(), ArchiveError> {
                if matches!(
                    meta.kind,
                    EntryKind::Dir | EntryKind::Symlink { .. } | EntryKind::Hardlink { .. }
                ) {
                    return Ok(());
                }
                let mut stream = self.open_entry(id)?;
                let mut buf = vec![0u8; CHUNK];
                loop {
                    if sink.is_cancelled() {
                        return Err(ArchiveError::Cancelled);
                    }
                    match stream.read(&mut buf) {
                        Ok(0) => return Ok(()),
                        Ok(n) => sink.write(&buf[..n]),
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                        Err(e) => return Err(classify_io(e)),
                    }
                }
            })();
            if matches!(&result, Err(ArchiveError::Cancelled)) {
                return Err(ArchiveError::Cancelled);
            }
            sink.on_entry_result(&meta, &result);
        }
        let archive_result = self.drain_frame();
        sink.on_archive_result(&archive_result);
        archive_result
    }
}

struct TarEntryStream {
    input: TarInput,
    meta: EntryMeta,
    remaining: u64,
    failed: bool,
}

impl Read for TarEntryStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.remaining == 0 || buf.is_empty() {
            return Ok(0);
        }
        if self.failed {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "tar entry stream already failed",
            ));
        }
        let want = (buf.len() as u64).min(self.remaining) as usize;
        match self.input.read(&mut buf[..want]) {
            Ok(0) => {
                self.failed = true;
                Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "tar entry data is truncated",
                ))
            }
            Ok(n) => {
                self.remaining -= n as u64;
                Ok(n)
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => Err(e),
            Err(e) => {
                self.failed = true;
                Err(e)
            }
        }
    }
}

impl EntryStream for TarEntryStream {
    fn meta(&self) -> &EntryMeta {
        &self.meta
    }
}
