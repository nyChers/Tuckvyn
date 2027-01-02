//! Tuckvyn TAR family format readers and writers.
//!
//! * `TarFormat` reads and writes plain POSIX ustar archives (PAX extended
//!   headers and GNU long-name / long-link records are understood on read).
//! * `TarGzFormat` reads and writes gzip-compressed TAR archives.
//! * `TarBz2Format`, `TarXzFormat` and `TarZstFormat` are read-only wrappers
//!   around the pure-Rust single-stream decoders.

mod name;
mod reader;
mod writer;

use std::path::Path;
use std::sync::Arc;

use tuckvyn_codec::{CreateCtx, FormatFactory, OpenCtx};
use tuckvyn_core::{
    ArchiveError, ArchiveReader, ArchiveWriter, CreateSpec, FormatCapabilities, FormatId, Method,
    ProbeScore,
};

pub use reader::TarArchiveReader;
pub use writer::TarWriter;

/// Decode CP437 bytes (used for legacy, non-UTF-8 TAR names).
pub(crate) fn decode_cp437(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b < 0x80 {
            out.push(b as char);
        } else {
            let ch = CP437_HIGH
                .chars()
                .nth((b - 0x80) as usize)
                .unwrap_or('\u{FFFD}');
            out.push(ch);
        }
    }
    out
}

const CP437_HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

// ---------------------------------------------------------------------------
// Probes and capabilities
// ---------------------------------------------------------------------------

fn has_suffix(path: &Path, suffixes: &[&str]) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    suffixes.iter().any(|s| name.ends_with(s))
}

/// True when `head` looks like a TAR header block (ustar magic or a plausible
/// old-style header whose checksum matches).
fn looks_like_tar_header(head: &[u8]) -> bool {
    if head.len() < 512 {
        return false;
    }
    if &head[257..262] == b"ustar" {
        return true;
    }
    if head[257..262].iter().any(|&b| b != 0) {
        return false;
    }
    // Old v7 header: validate the checksum.
    let Some(stored) = parse_octal_loose(&head[148..156]) else {
        return false;
    };
    let mut unsigned = 0u64;
    let mut signed = 0i64;
    for (i, &b) in head[..512].iter().enumerate() {
        let v = if (148..156).contains(&i) { b' ' } else { b };
        unsigned += v as u64;
        signed += (v as i8) as i64;
    }
    stored == unsigned || stored as i64 == signed
}

fn probe_compound(path: &Path, head: &[u8], magic: &[u8], suffixes: &[&str]) -> Option<ProbeScore> {
    let ext = has_suffix(path, suffixes);
    let m = head.starts_with(magic);
    if ext && m {
        Some(ProbeScore::STRONG)
    } else if ext {
        Some(ProbeScore::WEAK)
    } else if m {
        Some(ProbeScore::MEDIUM)
    } else {
        None
    }
}

const TAR_READ: &[Method] = &[Method::Store];
const TAR_WRITE: &[Method] = &[Method::Store];
const TARGZ_READ: &[Method] = &[Method::Deflate];
const TARGZ_WRITE: &[Method] = &[Method::Deflate];
const TARBZ2_READ: &[Method] = &[Method::Bzip2];
const TARXZ_READ: &[Method] = &[Method::Xz];
const TARZST_READ: &[Method] = &[Method::Zstd];

const TAR_CAPS: FormatCapabilities = {
    let mut c = FormatCapabilities::NONE;
    c.can_read = true;
    c.can_write = true;
    c.read_methods = TAR_READ;
    c.write_methods = TAR_WRITE;
    c.supports_fast_random_access = true;
    c
};

const TARGZ_CAPS: FormatCapabilities = {
    let mut c = FormatCapabilities::NONE;
    c.can_read = true;
    c.can_write = true;
    c.read_methods = TARGZ_READ;
    c.write_methods = TARGZ_WRITE;
    c
};

fn open_tar(
    path: &Path,
    format: FormatId,
    ctx: &OpenCtx,
) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
    let arc = Arc::clone(&ctx.codec);
    let hint = ctx.decode_hint.and_then(|h| h.name_encoding);
    Ok(Box::new(TarArchiveReader::open(path, format, arc, hint)?))
}

// ---------------------------------------------------------------------------
// Factories
// ---------------------------------------------------------------------------

/// Plain (uncompressed) TAR.
#[derive(Debug, Default, Clone, Copy)]
pub struct TarFormat;

impl FormatFactory for TarFormat {
    fn id(&self) -> FormatId {
        FormatId::Tar
    }

    fn probe(&self, path: &Path, head: &[u8]) -> Option<ProbeScore> {
        if looks_like_tar_header(head) {
            Some(ProbeScore::STRONG)
        } else if has_suffix(path, &[".tar"]) {
            Some(ProbeScore::WEAK)
        } else {
            None
        }
    }

    fn open(&self, path: &Path, ctx: &OpenCtx) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
        open_tar(path, FormatId::Tar, ctx)
    }

    fn create(
        &self,
        path: &Path,
        spec: &CreateSpec,
        ctx: &CreateCtx,
    ) -> Result<Box<dyn ArchiveWriter>, ArchiveError> {
        let _ = path;
        Ok(Box::new(TarWriter::create(spec, ctx)?))
    }

    fn capabilities(&self) -> FormatCapabilities {
        TAR_CAPS
    }
}

/// gzip-compressed TAR (`.tar.gz` / `.tgz`).
#[derive(Debug, Default, Clone, Copy)]
pub struct TarGzFormat;

impl FormatFactory for TarGzFormat {
    fn id(&self) -> FormatId {
        FormatId::TarGz
    }

    fn probe(&self, path: &Path, head: &[u8]) -> Option<ProbeScore> {
        probe_compound(path, head, &[0x1f, 0x8b], &[".tar.gz", ".tgz"])
    }

    fn open(&self, path: &Path, ctx: &OpenCtx) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
        open_tar(path, FormatId::TarGz, ctx)
    }

    fn create(
        &self,
        path: &Path,
        spec: &CreateSpec,
        ctx: &CreateCtx,
    ) -> Result<Box<dyn ArchiveWriter>, ArchiveError> {
        let _ = path;
        Ok(Box::new(TarWriter::create(spec, ctx)?))
    }

    fn capabilities(&self) -> FormatCapabilities {
        TARGZ_CAPS
    }
}

/// bzip2-compressed TAR, read-only (pure-Rust decoder).
#[derive(Debug, Default, Clone, Copy)]
pub struct TarBz2Format;

impl FormatFactory for TarBz2Format {
    fn id(&self) -> FormatId {
        FormatId::TarBz2
    }

    fn probe(&self, path: &Path, head: &[u8]) -> Option<ProbeScore> {
        probe_compound(path, head, b"BZh", &[".tar.bz2", ".tbz", ".tbz2"])
    }

    fn open(&self, path: &Path, ctx: &OpenCtx) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
        open_tar(path, FormatId::TarBz2, ctx)
    }

    fn create(
        &self,
        _path: &Path,
        _spec: &CreateSpec,
        _ctx: &CreateCtx,
    ) -> Result<Box<dyn ArchiveWriter>, ArchiveError> {
        Err(ArchiveError::UnsupportedFeature(
            "creating tar.bz2 archives",
        ))
    }

    fn capabilities(&self) -> FormatCapabilities {
        FormatCapabilities::read_only(TARBZ2_READ)
    }
}

/// xz-compressed TAR, read-only (pure-Rust decoder).
#[derive(Debug, Default, Clone, Copy)]
pub struct TarXzFormat;

impl FormatFactory for TarXzFormat {
    fn id(&self) -> FormatId {
        FormatId::TarXz
    }

    fn probe(&self, path: &Path, head: &[u8]) -> Option<ProbeScore> {
        probe_compound(
            path,
            head,
            &[0xfd, b'7', b'z', b'X', b'Z', 0x00],
            &[".tar.xz", ".txz"],
        )
    }

    fn open(&self, path: &Path, ctx: &OpenCtx) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
        open_tar(path, FormatId::TarXz, ctx)
    }

    fn create(
        &self,
        _path: &Path,
        _spec: &CreateSpec,
        _ctx: &CreateCtx,
    ) -> Result<Box<dyn ArchiveWriter>, ArchiveError> {
        Err(ArchiveError::UnsupportedFeature("creating tar.xz archives"))
    }

    fn capabilities(&self) -> FormatCapabilities {
        FormatCapabilities::read_only(TARXZ_READ)
    }
}

/// zstd-compressed TAR, read-only (pure-Rust decoder).
#[derive(Debug, Default, Clone, Copy)]
pub struct TarZstFormat;

impl FormatFactory for TarZstFormat {
    fn id(&self) -> FormatId {
        FormatId::TarZst
    }

    fn probe(&self, path: &Path, head: &[u8]) -> Option<ProbeScore> {
        probe_compound(
            path,
            head,
            &[0x28, 0xb5, 0x2f, 0xfd],
            &[".tar.zst", ".tzst"],
        )
    }

    fn open(&self, path: &Path, ctx: &OpenCtx) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
        open_tar(path, FormatId::TarZst, ctx)
    }

    fn create(
        &self,
        _path: &Path,
        _spec: &CreateSpec,
        _ctx: &CreateCtx,
    ) -> Result<Box<dyn ArchiveWriter>, ArchiveError> {
        Err(ArchiveError::UnsupportedFeature(
            "creating tar.zst archives",
        ))
    }

    fn capabilities(&self) -> FormatCapabilities {
        FormatCapabilities::read_only(TARZST_READ)
    }
}

/// Parse an octal field; returns `None` when the field is not valid octal.
fn parse_octal_loose(field: &[u8]) -> Option<u64> {
    let mut i = 0;
    while i < field.len() && (field[i] == b' ' || field[i] == 0) {
        i += 1;
    }
    let mut value: u64 = 0;
    let mut any = false;
    while i < field.len() && field[i] >= b'0' && field[i] <= b'7' {
        value = value
            .checked_mul(8)?
            .checked_add((field[i] - b'0') as u64)?;
        any = true;
        i += 1;
    }
    if !any {
        return None;
    }
    // The rest must be padding (NUL or space).
    if field[i..].iter().any(|&b| b != 0 && b != b' ') {
        return None;
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cp437_table_has_128_entries() {
        assert_eq!(CP437_HIGH.chars().count(), 128);
        assert_eq!(decode_cp437(&[0x80, 0x82, 0xE1, b'a']), "Çéßa");
    }

    #[test]
    fn octal_parser_handles_padding() {
        assert_eq!(parse_octal_loose(b"000644 \0"), Some(0o644));
        assert_eq!(parse_octal_loose(b"00000000000\0"), Some(0));
        assert_eq!(parse_octal_loose(b"            "), None);
        assert_eq!(parse_octal_loose(b"12x"), None);
    }

    #[test]
    fn tar_header_probe() {
        let mut head = vec![0u8; 512];
        head[257..263].copy_from_slice(b"ustar\0");
        assert!(TarFormat.probe(Path::new("x.bin"), &head).is_some());
        assert!(TarFormat.probe(Path::new("x.tar"), &[]).is_some());
        assert!(TarFormat.probe(Path::new("x.zip"), &[]).is_none());
    }
}
