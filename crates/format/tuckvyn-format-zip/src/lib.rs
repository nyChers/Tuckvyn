//! Tuckvyn ZIP format reader and writer.
//!
//! * Reading: Store, Deflate, BZip2 and Zstandard entries, ZIP64, data
//!   descriptors (sizes are taken from the central directory), UTF-8 and
//!   CP437 names, Info-ZIP Unicode Path extras, Info-ZIP UT timestamps,
//!   ZipCrypto and WinZip AES-128 / AES-256 encryption, Unix permissions and
//!   symlinks.
//! * Writing: Store and Deflate entries, ZIP64, UTF-8 names, Unix
//!   permissions, symlinks, ZipCrypto and WinZip AES-128 / AES-256
//!   encryption.

mod dos;
mod reader;
mod writer;

use std::io;
use std::path::Path;

use tuckvyn_codec::{CreateCtx, FormatFactory, OpenCtx};
use tuckvyn_core::{
    ArchiveError, ArchiveReader, ArchiveWriter, CreateSpec, FormatCapabilities, FormatId, Method,
    ProbeScore,
};

pub use reader::ZipArchiveReader;
pub use writer::ZipWriter;

// Record signatures.
pub(crate) const SIG_LOCAL: u32 = 0x0403_4b50;
pub(crate) const SIG_CENTRAL: u32 = 0x0201_4b50;
pub(crate) const SIG_EOCD: u32 = 0x0605_4b50;
pub(crate) const SIG_ZIP64_EOCD: u32 = 0x0606_4b50;
pub(crate) const SIG_ZIP64_LOCATOR: u32 = 0x0706_4b50;

// Compression method numbers.
pub(crate) const METHOD_STORE: u16 = 0;
pub(crate) const METHOD_DEFLATE: u16 = 8;
pub(crate) const METHOD_DEFLATE64: u16 = 9;
pub(crate) const METHOD_BZIP2: u16 = 12;
pub(crate) const METHOD_LZMA: u16 = 14;
pub(crate) const METHOD_ZSTD: u16 = 93;
pub(crate) const METHOD_AES: u16 = 99;

/// Capabilities advertised for ZIP archives.
pub(crate) fn zip_capabilities() -> FormatCapabilities {
    let mut c = FormatCapabilities::NONE;
    c.can_read = true;
    c.can_write = true;
    c.read_methods = &[Method::Store, Method::Deflate, Method::Bzip2, Method::Zstd];
    c.write_methods = &[Method::Store, Method::Deflate];
    c.supports_aes256_write = true;
    c.supports_fast_random_access = true;
    c
}

/// Human readable name for a ZIP compression method number.
pub(crate) fn method_name(method: u16) -> String {
    match method {
        METHOD_STORE => "store".to_string(),
        METHOD_DEFLATE => "deflate".to_string(),
        METHOD_BZIP2 => "bzip2".to_string(),
        METHOD_ZSTD => "zstd".to_string(),
        other => format!("method-{other}"),
    }
}

// ---------------------------------------------------------------------------
// Small self-contained helpers (no extra dependencies for the format layer)
// ---------------------------------------------------------------------------

const fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

static CRC_TABLE: [u32; 256] = crc_table();

/// Standard IEEE CRC-32 (reflected polynomial 0xEDB88320) as used by ZIP.
pub(crate) fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = CRC_TABLE[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

/// Fill `buf` with cryptographically secure random bytes.
#[cfg(windows)]
pub(crate) fn random_bytes(buf: &mut [u8]) -> io::Result<()> {
    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptGenRandom(
            h_algorithm: *mut core::ffi::c_void,
            pb_buffer: *mut u8,
            cb_buffer: u32,
            dw_flags: u32,
        ) -> i32;
    }
    const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;
    if buf.is_empty() {
        return Ok(());
    }
    let len = u32::try_from(buf.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "RNG buffer too large"))?;
    // SAFETY: `buf` is a valid writable slice of `len` bytes for the duration
    // of the call and the algorithm handle may be null when using the system RNG.
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            buf.as_mut_ptr(),
            len,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        Err(io::Error::other(format!(
            "BCryptGenRandom failed with status 0x{:08x}",
            status as u32
        )))
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
pub(crate) fn random_bytes(buf: &mut [u8]) -> io::Result<()> {
    use std::io::Read;
    let mut f = std::fs::File::open("/dev/urandom")?;
    f.read_exact(buf)
}

/// Decode CP437 bytes (the legacy ZIP name encoding when no UTF-8 flag is set).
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

fn has_suffix(path: &Path, suffixes: &[&str]) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    suffixes.iter().any(|s| name.ends_with(s))
}

/// Normalise an archive entry name: forward slashes, no leading `./` or `/`,
/// directories end with `/`.
pub(crate) fn sanitize_name(input: &str, is_dir: bool) -> String {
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
pub(crate) fn source_mode(meta: &std::fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    Some(meta.permissions().mode() & 0o7777)
}

#[cfg(not(unix))]
pub(crate) fn source_mode(_meta: &std::fs::Metadata) -> Option<u32> {
    None
}

// ---------------------------------------------------------------------------
// Format factory
// ---------------------------------------------------------------------------

/// ZIP archive format factory.
#[derive(Clone, Copy, Debug, Default)]
pub struct ZipFormat;

impl FormatFactory for ZipFormat {
    fn id(&self) -> FormatId {
        FormatId::Zip
    }

    fn probe(&self, path: &Path, head: &[u8]) -> Option<ProbeScore> {
        if head.starts_with(b"PK\x03\x04")
            || head.starts_with(b"PK\x05\x06")
            || head.starts_with(b"PK\x07\x08")
        {
            return Some(ProbeScore::STRONG);
        }
        if has_suffix(path, &[".zip", ".zipx"]) {
            return Some(ProbeScore::WEAK);
        }
        None
    }

    fn open(&self, path: &Path, ctx: &OpenCtx) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
        Ok(Box::new(ZipArchiveReader::open(path, ctx)?))
    }

    fn create(
        &self,
        _path: &Path,
        spec: &CreateSpec,
        ctx: &CreateCtx,
    ) -> Result<Box<dyn ArchiveWriter>, ArchiveError> {
        Ok(Box::new(ZipWriter::create(spec, ctx)?))
    }

    fn capabilities(&self) -> FormatCapabilities {
        zip_capabilities()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_known_answers() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"hello world"), 0x0D4A_1185);
    }

    #[test]
    fn cp437_decoding() {
        assert_eq!(decode_cp437(&[0x82, b'.', b't', b'x', b't']), "é.txt");
        assert_eq!(decode_cp437(b"plain"), "plain");
    }

    #[test]
    fn sanitize_names() {
        assert_eq!(sanitize_name("./a\\b/", true), "a/b/");
        assert_eq!(sanitize_name("/x/y.txt", false), "x/y.txt");
        assert_eq!(sanitize_name("z", false), "z");
    }
}
