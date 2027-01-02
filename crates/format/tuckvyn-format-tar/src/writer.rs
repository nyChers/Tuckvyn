//! TAR / tar.gz writer.
//!
//! * Plain TAR is written with POSIX ustar headers; names longer than the
//!   ustar limits (100+155 bytes split on `/`, or >100 byte link targets) are
//!   carried in PAX extended headers (`x` records).
//! * tar.gz feeds the same TAR byte stream into the gzip pipe from
//!   `tuckvyn-format-stream`.

use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use tuckvyn_codec::{CreateCtx, DeflateLevel};
use tuckvyn_core::{
    AddSource, AddSpec, ArchiveError, ArchiveWriter, CreateSpec, FormatId, Method, MethodChoice,
    TimeStamp, WriteSummary,
};
use tuckvyn_format_stream::GzipPipe;

const BLOCK: usize = 512;
const COPY_BUF: usize = 64 * 1024;
/// Largest value representable in an 11-digit octal field (8 GiB - 1).
/// Largest value representable in an 11-digit octal mtime field.
const MAX_MTIME: i64 = ((1u64 << 33) - 1) as i64;

// ---------------------------------------------------------------------------
// Low-level header helpers
// ---------------------------------------------------------------------------

fn put_str(block: &mut [u8; BLOCK], start: usize, len: usize, bytes: &[u8]) {
    let n = bytes.len().min(len);
    block[start..start + n].copy_from_slice(&bytes[..n]);
}

fn put_octal(block: &mut [u8; BLOCK], start: usize, len: usize, value: u64) {
    let digits = len - 1;
    let max = if 3 * digits >= 63 {
        u64::MAX
    } else {
        (1u64 << (3 * digits)) - 1
    };
    if value <= max {
        let s = format!("{:0width$o}", value, width = digits);
        block[start..start + digits].copy_from_slice(s.as_bytes());
        block[start + digits] = 0;
    } else {
        // GNU base-256 encoding (big-endian, high bit of the first byte set).
        let mut buf = vec![0u8; len];
        buf[0] = 0x80;
        let be = value.to_be_bytes();
        let copy_len = be.len().min(len - 1);
        buf[len - copy_len..].copy_from_slice(&be[be.len() - copy_len..]);
        block[start..start + len].copy_from_slice(&buf);
    }
}

#[allow(clippy::too_many_arguments)]
fn build_header(
    name_field: &[u8],
    prefix_field: &[u8],
    mode: u32,
    size: u64,
    mtime: u64,
    typeflag: u8,
    link_field: &[u8],
) -> [u8; BLOCK] {
    let mut b = [0u8; BLOCK];
    put_str(&mut b, 0, 100, name_field);
    put_octal(&mut b, 100, 8, (mode & 0o7777) as u64);
    put_octal(&mut b, 108, 8, 0); // uid
    put_octal(&mut b, 116, 8, 0); // gid
    put_octal(&mut b, 124, 12, size);
    put_octal(&mut b, 136, 12, mtime);
    // Checksum field is summed as 8 spaces.
    for byte in &mut b[148..156] {
        *byte = b' ';
    }
    b[156] = typeflag;
    put_str(&mut b, 157, 100, link_field);
    b[257..263].copy_from_slice(b"ustar\0");
    b[263..265].copy_from_slice(b"00");
    put_octal(&mut b, 329, 8, 0); // devmajor
    put_octal(&mut b, 337, 8, 0); // devminor
    put_str(&mut b, 345, 155, prefix_field);
    let sum: u64 = b.iter().map(|&v| v as u64).sum();
    let chk = format!("{:06o}\0 ", sum);
    b[148..156].copy_from_slice(chk.as_bytes());
    b
}

/// Try to split a long name into the ustar `prefix` (≤155) and `name` (≤100)
/// fields on a `/` boundary, keeping the longest possible name part.
fn split_ustar(name: &[u8]) -> Option<(&[u8], &[u8])> {
    if name.len() <= 100 {
        return None;
    }
    let start = name.len().saturating_sub(101).max(1);
    let end = 155.min(name.len().saturating_sub(1));
    for i in start..=end {
        if name[i] == b'/' && i + 1 < name.len() {
            let rest = &name[i + 1..];
            if rest.len() <= 100 {
                return Some((&name[..i], rest));
            }
        }
    }
    None
}

fn truncate_utf8(name: &[u8], max: usize) -> Vec<u8> {
    if name.len() <= max {
        return name.to_vec();
    }
    let mut cut = max;
    while cut > 0 && std::str::from_utf8(&name[..cut]).is_err() {
        cut -= 1;
    }
    if cut == 0 {
        name[..max].to_vec()
    } else {
        name[..cut].to_vec()
    }
}

/// Build one PAX extended header record (`"<len> <key>=<value>\n"`).
fn pax_record(key: &str, value: &str) -> Vec<u8> {
    let base = key.len() + value.len() + 3; // ' ', '=', '\n'
    let mut len = base + 1;
    loop {
        let digits = len.to_string().len();
        let total = base + digits;
        if total == len {
            break;
        }
        len = total;
    }
    let mut out = Vec::with_capacity(len);
    out.extend_from_slice(format!("{len} {key}={value}\n").as_bytes());
    debug_assert_eq!(out.len(), len);
    out
}

fn pax_mtime_string(ts: TimeStamp) -> String {
    if ts.nanos == 0 {
        return ts.secs.to_string();
    }
    if ts.secs >= 0 {
        format!("{}.{:09}", ts.secs, ts.nanos)
    } else {
        let int = ts.secs + 1;
        let frac = 1_000_000_000 - ts.nanos;
        if int == 0 {
            format!("-0.{:09}", frac)
        } else {
            format!("{}.{:09}", int, frac)
        }
    }
}

fn sanitize_name(input: &str, is_dir: bool) -> String {
    let mut s = input.replace('\\', "/");
    loop {
        if let Some(rest) = s.strip_prefix("./") {
            s = rest.to_string();
        } else if let Some(rest) = s.strip_prefix('/') {
            s = rest.to_string();
        } else {
            break;
        }
    }
    while s.ends_with('/') {
        s.pop();
    }
    if is_dir {
        s.push('/');
    }
    s
}

#[cfg(unix)]
fn source_mode(meta: &fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    Some(meta.permissions().mode() & 0o7777)
}

#[cfg(not(unix))]
fn source_mode(_meta: &fs::Metadata) -> Option<u32> {
    None
}

// ---------------------------------------------------------------------------
// Writer
// ---------------------------------------------------------------------------

enum TarOut {
    Plain(BufWriter<File>),
    Gzip(GzipPipe),
}

pub struct TarWriter {
    arch_format: FormatId,
    temp_path: PathBuf,
    out: Option<TarOut>,
    entries: u64,
    bytes_in: u64,
}

impl TarWriter {
    pub(crate) fn create(spec: &CreateSpec, ctx: &CreateCtx) -> Result<Self, ArchiveError> {
        if spec.encrypt.is_some() {
            return Err(ArchiveError::UnsupportedFeature("encrypting TAR archives"));
        }
        let arch_format = spec.format;
        let out = match arch_format {
            FormatId::Tar => {
                match spec.method {
                    MethodChoice::Auto => {}
                    MethodChoice::Specific(Method::Store) => {}
                    MethodChoice::Specific(_) => {
                        return Err(ArchiveError::UnsupportedFeature(
                            "compression methods other than store in plain TAR",
                        ));
                    }
                }
                let file = File::create(&ctx.temp_path)?;
                TarOut::Plain(BufWriter::with_capacity(256 * 1024, file))
            }
            FormatId::TarGz => {
                match spec.method {
                    MethodChoice::Auto => {}
                    MethodChoice::Specific(Method::Deflate) => {}
                    MethodChoice::Specific(_) => {
                        return Err(ArchiveError::UnsupportedFeature(
                            "compression methods other than deflate in tar.gz",
                        ));
                    }
                }
                let pipe = GzipPipe::open(
                    &ctx.temp_path,
                    Arc::clone(&ctx.codec),
                    DeflateLevel::from_compression_level(spec.level),
                    None,
                )?;
                TarOut::Gzip(pipe)
            }
            _ => {
                return Err(ArchiveError::UnsupportedFeature(
                    "creating this TAR variant",
                ));
            }
        };
        Ok(Self {
            arch_format,
            temp_path: ctx.temp_path.clone(),
            out: Some(out),
            entries: 0,
            bytes_in: 0,
        })
    }

    fn write_bytes(&mut self, data: &[u8]) -> Result<(), ArchiveError> {
        match self.out.as_mut() {
            Some(TarOut::Plain(w)) => {
                w.write_all(data)?;
                Ok(())
            }
            Some(TarOut::Gzip(p)) => p.write(data),
            None => Err(ArchiveError::internal("TAR writer is already closed")),
        }
    }

    fn write_padding(&mut self, len: u64, size: u64) -> Result<(), ArchiveError> {
        let rem = size % len;
        if rem == 0 {
            return Ok(());
        }
        let pad = len - rem;
        let zeros = [0u8; BLOCK];
        let full = (pad / BLOCK as u64) as usize;
        let tail = (pad % BLOCK as u64) as usize;
        for _ in 0..full {
            self.write_bytes(&zeros)?;
        }
        if tail > 0 {
            self.write_bytes(&zeros[..tail])?;
        }
        Ok(())
    }
}

impl ArchiveWriter for TarWriter {
    fn format(&self) -> FormatId {
        self.arch_format
    }

    fn add(&mut self, src: AddSource, spec: AddSpec) -> Result<(), ArchiveError> {
        if self.out.is_none() {
            return Err(ArchiveError::internal("TAR writer is already closed"));
        }
        if spec.encryption.is_some() {
            return Err(ArchiveError::UnsupportedFeature(
                "per-entry encryption in TAR",
            ));
        }
        if let Some(m) = spec.method {
            let ok = match self.arch_format {
                FormatId::Tar => matches!(m, Method::Store),
                FormatId::TarGz => matches!(m, Method::Deflate | Method::Store),
                _ => false,
            };
            if !ok {
                return Err(ArchiveError::UnsupportedFeature(
                    "requested compression method is not available for TAR",
                ));
            }
        }

        let meta = fs::symlink_metadata(&src.path)?;
        let ft = meta.file_type();
        let is_dir = ft.is_dir();
        let is_file = ft.is_file();
        let is_symlink = ft.is_symlink();
        if !(is_dir || is_file || is_symlink) {
            return Err(ArchiveError::UnsupportedFeature(
                "TAR cannot store sockets, FIFOs or device files",
            ));
        }

        let raw_name = match &src.arcname {
            Some(p) => p.display.clone(),
            None => src
                .path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_string())
                .ok_or_else(|| {
                    ArchiveError::Io(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "source path has no usable file name",
                    ))
                })?,
        };
        let name = sanitize_name(&raw_name, is_dir);
        if name.is_empty() || name == "/" {
            return Err(ArchiveError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "archive entry name is empty",
            )));
        }
        let name_bytes = name.into_bytes();

        let link_bytes: Vec<u8> = if is_symlink {
            let target = fs::read_link(&src.path)?;
            let s = target.to_string_lossy().replace('\\', "/");
            s.into_bytes()
        } else {
            Vec::new()
        };

        let size: u64 = if is_file { meta.len() } else { 0 };
        let mode: u32 = spec
            .unix_mode
            .or_else(|| source_mode(&meta))
            .unwrap_or(if is_dir {
                0o755
            } else if is_symlink {
                0o777
            } else {
                0o644
            })
            & 0o7777;
        let mtime = spec
            .mtime
            .or_else(|| meta.modified().ok().map(TimeStamp::from_system_time))
            .unwrap_or_default();
        let explicit_mtime = spec.mtime.is_some();

        // PAX records for anything ustar cannot express directly.
        let mut pax: Vec<u8> = Vec::new();
        let name_field: Vec<u8>;
        let prefix_field: Vec<u8>;
        let mut pax_path = false;
        if name_bytes.len() <= 100 {
            name_field = name_bytes.clone();
            prefix_field = Vec::new();
        } else if let Some((prefix, rest)) = split_ustar(&name_bytes) {
            name_field = rest.to_vec();
            prefix_field = prefix.to_vec();
        } else {
            let name_str = String::from_utf8_lossy(&name_bytes).into_owned();
            pax.extend_from_slice(&pax_record("path", &name_str));
            pax_path = true;
            name_field = truncate_utf8(&name_bytes, 100);
            prefix_field = Vec::new();
        }
        // TAR has no name-encoding field: a non-ASCII ustar `name` could only be
        // decoded by guessing the producer's code page. Always pair it with a
        // UTF-8 PAX `path` record so every reader gets the exact name back.
        if !pax_path && !name_bytes.is_ascii() {
            let name_str = String::from_utf8_lossy(&name_bytes).into_owned();
            pax.extend_from_slice(&pax_record("path", &name_str));
        }

        let mut pax_link = false;
        let link_field: Vec<u8> = if link_bytes.len() <= 100 {
            link_bytes.clone()
        } else {
            let s = String::from_utf8_lossy(&link_bytes).into_owned();
            pax.extend_from_slice(&pax_record("linkpath", &s));
            pax_link = true;
            truncate_utf8(&link_bytes, 100)
        };
        if !pax_link && !link_bytes.is_ascii() {
            let s = String::from_utf8_lossy(&link_bytes).into_owned();
            pax.extend_from_slice(&pax_record("linkpath", &s));
        }

        let use_pax_mtime =
            (explicit_mtime && mtime.nanos != 0) || mtime.secs < 0 || mtime.secs > MAX_MTIME;
        if use_pax_mtime {
            let s = pax_mtime_string(mtime);
            pax.extend_from_slice(&pax_record("mtime", &s));
        }
        let header_mtime: u64 = if mtime.secs >= 0 && mtime.secs <= MAX_MTIME {
            mtime.secs as u64
        } else {
            0
        };

        if !pax.is_empty() {
            let pax_header = build_header(
                b"././@PaxHeader",
                b"",
                0o644,
                pax.len() as u64,
                header_mtime,
                b'x',
                b"",
            );
            self.write_bytes(&pax_header)?;
            self.write_bytes(&pax)?;
            self.write_padding(BLOCK as u64, pax.len() as u64)?;
        }

        let typeflag = if is_dir {
            b'5'
        } else if is_symlink {
            b'2'
        } else {
            b'0'
        };
        let header_size = if is_file { size } else { 0 };
        let header = build_header(
            &name_field,
            &prefix_field,
            mode,
            header_size,
            header_mtime,
            typeflag,
            &link_field,
        );
        self.write_bytes(&header)?;

        if is_file {
            let file = File::open(&src.path)?;
            let mut reader = file.take(size);
            let mut buf = vec![0u8; COPY_BUF];
            let mut copied: u64 = 0;
            loop {
                let n = match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(ArchiveError::Io(e)),
                };
                self.write_bytes(&buf[..n])?;
                copied += n as u64;
            }
            if copied != size {
                return Err(ArchiveError::Io(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "source file shrank while being archived",
                )));
            }
            self.write_padding(BLOCK as u64, size)?;
            self.bytes_in += copied;
        }
        let _ = header_size;
        self.entries += 1;
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<WriteSummary, ArchiveError> {
        let mut this = *self;
        let out = this
            .out
            .take()
            .ok_or_else(|| ArchiveError::internal("TAR writer is already closed"))?;
        // Two zero blocks terminate a TAR archive.
        let end = [0u8; 2 * BLOCK];
        match out {
            TarOut::Plain(mut w) => {
                w.write_all(&end)?;
                w.flush()?;
                drop(w);
                let bytes_out = fs::metadata(&this.temp_path)?.len();
                Ok(WriteSummary {
                    entries: this.entries,
                    bytes_in: this.bytes_in,
                    bytes_out,
                    warnings: Vec::new(),
                })
            }
            TarOut::Gzip(mut p) => {
                p.write(&end)?;
                let counters = p.finish()?;
                Ok(WriteSummary {
                    entries: this.entries,
                    bytes_in: this.bytes_in,
                    bytes_out: counters.bytes_out,
                    warnings: Vec::new(),
                })
            }
        }
    }

    fn abort(self: Box<Self>) {
        let mut this = *self;
        if let Some(out) = this.out.take() {
            drop(out);
        }
        let _ = fs::remove_file(&this.temp_path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pax_record_length_is_self_consistent() {
        for (k, v) in [
            ("path", "short"),
            (
                "path",
                "a/very/long/path/that/goes/on/and/on/and/on/for/a/while/to/push/the/length/over/a/single/digit",
            ),
            ("mtime", "1700000000.123456789"),
        ] {
            let rec = pax_record(k, v);
            let sp = rec.iter().position(|&b| b == b' ').unwrap();
            let len: usize = std::str::from_utf8(&rec[..sp]).unwrap().parse().unwrap();
            assert_eq!(len, rec.len());
            assert_eq!(rec.last(), Some(&b'\n'));
            assert!(rec.ends_with(format!(" {k}={v}\n").as_bytes()));
        }
    }

    #[test]
    fn ustar_split_prefers_long_name() {
        let long = "a".repeat(120);
        let name = format!("{long}/file.txt");
        let (prefix, rest) = split_ustar(name.as_bytes()).unwrap();
        assert!(prefix.len() <= 155);
        assert!(rest.len() <= 100);
        assert!(rest.ends_with(b"file.txt"));
        assert!(split_ustar(&"x".repeat(200).into_bytes()).is_none());
        let deep = format!(
            "{}/{}/{}/file.txt",
            "d".repeat(80),
            "e".repeat(40),
            "a".repeat(90)
        );
        let (p, n) = split_ustar(deep.as_bytes()).unwrap();
        assert!(p.len() <= 155 && n.len() <= 100);
        assert!(n.ends_with(b"/file.txt"));
    }

    #[test]
    fn pax_mtime_negative() {
        assert_eq!(pax_mtime_string(TimeStamp::new(5, 0)), "5");
        assert_eq!(
            pax_mtime_string(TimeStamp::new(5, 500_000_000)),
            "5.500000000"
        );
        assert_eq!(
            pax_mtime_string(TimeStamp::new(-1, 500_000_000)),
            "-0.500000000"
        );
        assert_eq!(
            pax_mtime_string(TimeStamp::new(-2, 250_000_000)),
            "-1.750000000"
        );
    }
}
