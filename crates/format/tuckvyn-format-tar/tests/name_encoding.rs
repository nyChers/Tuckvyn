//! TAR entry-name encoding tests.
//!
//! TAR has no name-encoding field. These tests pin the decoding policy for
//! legacy (non-UTF-8, no PAX) names — Bandizip on Chinese Windows writes GBK
//! bytes — and pin that the writer always emits a UTF-8 PAX `path` record for
//! non-ASCII names. See `docs/design/adr-tar-name-encoding.md`.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use tuckvyn_codec::{CodecProvider, CreateCtx, DeflateLevel, FormatFactory, OpenCtx};
use tuckvyn_core::{
    AddSource, AddSpec, ArchPath, CompressionLevel, CreateSpec, DecodeHint, EntryId, EntryKind,
    FormatId, NameEncoding, NameEncodingSource,
};
use tuckvyn_format_stream::GzipPipe;
use tuckvyn_format_tar::{TarFormat, TarGzFormat};

/// GBK (CP936) bytes of `unicode-你好-世界-日本語.txt`, stored without a PAX
/// record — exactly what Bandizip writes for a non-ASCII name on Chinese
/// Windows.
const GBK_UNICODE_NAME: &[u8] =
    b"unicode-\xC4\xE3\xBA\xC3-\xCA\xC0\xBD\xE7-\xC8\xD5\xB1\xBE\xD5\x5A.txt";

/// The decoded name a GBK host must produce.
const GBK_UNICODE_NAME_UTF8: &str = "unicode-你好-世界-日本語.txt";

/// The historic CP437 fallback decode of the same bytes (non-Windows hosts).
const CP437_UNICODE_NAME: &str = "unicode-─π║├-╩└╜τ-╚╒▒╛╒Z.txt";

fn codec() -> Arc<dyn CodecProvider> {
    Arc::new(tuckvyn_codec_hp::HpCodec)
}

fn open_ctx() -> OpenCtx {
    OpenCtx {
        password: None,
        read_only: true,
        codec: codec(),
        decode_hint: None,
    }
}

fn open_ctx_with(encoding: NameEncoding) -> OpenCtx {
    OpenCtx {
        password: None,
        read_only: true,
        codec: codec(),
        decode_hint: Some(DecodeHint {
            name_encoding: Some(encoding),
        }),
    }
}

fn create_ctx(temp: &Path) -> CreateCtx {
    CreateCtx {
        temp_path: temp.to_path_buf(),
        codec: codec(),
    }
}

fn tmp_path(dir: &Path, name: &str) -> std::path::PathBuf {
    dir.join(format!(".{name}.tuckvyn-tmp"))
}

fn put_octal(field: &mut [u8], value: u64) {
    let digits = format!("{:0width$o}", value, width = field.len() - 1);
    field[..digits.len()].copy_from_slice(digits.as_bytes());
    field[digits.len()] = 0;
}

fn write_checksum(header: &mut [u8; 512]) {
    header[148..156].fill(b' ');
    let sum: u64 = header.iter().map(|&b| u64::from(b)).sum();
    let digits = format!("{sum:06o}");
    assert_eq!(digits.len(), 6);
    header[148..154].copy_from_slice(digits.as_bytes());
    header[154] = 0;
    header[155] = b' ';
}

/// Builds one ustar header with `name` in the legacy 100-byte field (no PAX).
fn ustar_header(name: &[u8], size: u64, typeflag: u8) -> [u8; 512] {
    assert!(name.len() <= 100);
    let mut header = [0u8; 512];
    header[..name.len()].copy_from_slice(name);
    put_octal(&mut header[100..108], 0o644);
    put_octal(&mut header[108..116], 0);
    put_octal(&mut header[116..124], 0);
    put_octal(&mut header[124..136], size);
    put_octal(&mut header[136..148], 0);
    header[148..156].fill(b' ');
    header[156] = typeflag;
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    write_checksum(&mut header);
    header
}

fn append_padded(out: &mut Vec<u8>, data: &[u8]) {
    out.extend_from_slice(data);
    let pad = (512 - data.len() % 512) % 512;
    out.resize(out.len() + pad, 0);
}

/// A one-entry plain TAR with the given legacy name bytes and no PAX record.
fn tar_with_legacy_name(name: &[u8], content: &[u8]) -> Vec<u8> {
    let mut tar = Vec::new();
    tar.extend_from_slice(&ustar_header(name, content.len() as u64, b'0'));
    append_padded(&mut tar, content);
    tar.extend_from_slice(&[0u8; 1024]);
    tar
}

/// Builds a PAX extended-header record (`LEN key=value\n`).
fn pax_record(key: &str, value: &str) -> Vec<u8> {
    let data = format!("{key}={value}\n");
    let mut len = data.len() + 2;
    loop {
        let record = format!("{len} {data}");
        if record.len() == len {
            return record.into_bytes();
        }
        len = record.len();
    }
}

fn write_file(dir: &Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

#[cfg(windows)]
fn host_ansi_code_page() -> u32 {
    // SAFETY: GetACP takes no arguments and has no side effects.
    unsafe { windows_sys::Win32::Globalization::GetACP() }
}

/// Decodes `raw` with a Windows code page the way a Windows reader (Explorer,
/// 7-Zip) does; used to check the reader adopts the host ANSI code page.
#[cfg(windows)]
fn ansi_decode(raw: &[u8], codepage: u32) -> String {
    // SAFETY: the first call only asks for the output length; the second fills
    // a buffer of exactly that length.
    unsafe {
        let len = raw.len() as i32;
        let required = windows_sys::Win32::Globalization::MultiByteToWideChar(
            codepage,
            0,
            raw.as_ptr(),
            len,
            std::ptr::null_mut(),
            0,
        );
        assert!(required > 0);
        let mut wide = vec![0u16; required as usize];
        let written = windows_sys::Win32::Globalization::MultiByteToWideChar(
            codepage,
            0,
            raw.as_ptr(),
            len,
            wide.as_mut_ptr(),
            required,
        );
        wide.truncate(written as usize);
        String::from_utf16_lossy(&wide)
    }
}

// ---------------------------------------------------------------------------
// Reading legacy (non-UTF-8, non-PAX) names
// ---------------------------------------------------------------------------

#[test]
fn gbk_name_decodes_with_the_host_policy() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("gbk.tar");
    fs::write(&archive, tar_with_legacy_name(GBK_UNICODE_NAME, b"hello")).unwrap();

    let mut reader = TarFormat.open(&archive, &open_ctx()).unwrap();
    assert_eq!(reader.len(), 1);
    let meta = reader.entry(EntryId(0)).unwrap();
    assert!(matches!(meta.kind, EntryKind::File));

    #[cfg(windows)]
    {
        let codepage = host_ansi_code_page();
        // The decoded name must match what the host ANSI code page produces,
        // never the CP437 mojibake.
        assert_eq!(meta.path.as_str(), ansi_decode(GBK_UNICODE_NAME, codepage));
        if codepage != 437 {
            assert_ne!(meta.path.encoding, NameEncoding::Cp437);
            assert_ne!(meta.path.as_str(), CP437_UNICODE_NAME);
        }
        if codepage == 936 {
            assert_eq!(meta.path.as_str(), GBK_UNICODE_NAME_UTF8);
            assert_eq!(meta.path.encoding, NameEncoding::Gbk);
            assert!(
                matches!(meta.path.source, NameEncodingSource::Auto { .. }),
                "host-code-page decoding must be recorded as an automatic source, got {:?}",
                meta.path.source
            );
        }
    }
    #[cfg(not(windows))]
    {
        assert_eq!(meta.path.as_str(), CP437_UNICODE_NAME);
        assert_eq!(meta.path.encoding, NameEncoding::Cp437);
        assert_eq!(meta.path.source, NameEncodingSource::FallbackCp437);
    }

    let stream = reader.open_entry(EntryId(0)).unwrap();
    let bytes = read_all(stream);
    assert_eq!(bytes, b"hello");
}

#[test]
fn explicit_gbk_hint_redecodes_legacy_names() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("gbk-hint.tar");
    fs::write(&archive, tar_with_legacy_name(GBK_UNICODE_NAME, b"hello")).unwrap();

    let reader = TarFormat
        .open(&archive, &open_ctx_with(NameEncoding::Gbk))
        .unwrap();
    let meta = reader.entry(EntryId(0)).unwrap();
    #[cfg(windows)]
    {
        assert_eq!(meta.path.as_str(), GBK_UNICODE_NAME_UTF8);
        assert_eq!(meta.path.encoding, NameEncoding::Gbk);
        assert_eq!(meta.path.source, NameEncodingSource::Manual);
    }
    #[cfg(not(windows))]
    {
        // No Windows code pages are available: the hint cannot be applied and
        // the CP437 fallback remains.
        assert_eq!(meta.path.as_str(), CP437_UNICODE_NAME);
        assert_eq!(meta.path.source, NameEncodingSource::FallbackCp437);
    }
}

#[test]
fn utf8_name_wins_over_legacy_decoding() {
    let name = "unicode-你好-世界-日本語-Ελληνικά.txt";
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("utf8.tar");
    fs::write(&archive, tar_with_legacy_name(name.as_bytes(), b"utf8")).unwrap();

    let reader = TarFormat.open(&archive, &open_ctx()).unwrap();
    let meta = reader.entry(EntryId(0)).unwrap();
    assert_eq!(meta.path.as_str(), name);
    assert_eq!(meta.path.encoding, NameEncoding::Utf8);
    assert_eq!(meta.path.source, NameEncodingSource::ValidUtf8);
}

#[test]
fn pax_path_overrides_legacy_header_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("pax.tar");
    let mut tar = Vec::new();
    let pax = pax_record("path", GBK_UNICODE_NAME_UTF8);
    tar.extend_from_slice(&ustar_header(b"././@PaxHeader", pax.len() as u64, b'x'));
    append_padded(&mut tar, &pax);
    tar.extend_from_slice(&ustar_header(GBK_UNICODE_NAME, 5, b'0'));
    append_padded(&mut tar, b"hello");
    tar.extend_from_slice(&[0u8; 1024]);
    fs::write(&archive, tar).unwrap();

    let reader = TarFormat.open(&archive, &open_ctx()).unwrap();
    assert_eq!(reader.len(), 1, "PAX headers must not be listed");
    let meta = reader.entry(EntryId(0)).unwrap();
    assert_eq!(meta.path.as_str(), GBK_UNICODE_NAME_UTF8);
    assert_eq!(meta.path.encoding, NameEncoding::Utf8);
    assert_eq!(meta.path.source, NameEncodingSource::ValidUtf8);
}

#[test]
fn tar_gz_gbk_name_uses_the_same_policy() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("gbk.tar.gz");
    let pipe = GzipPipe::open(
        &archive,
        codec(),
        DeflateLevel::from_compression_level(CompressionLevel::Normal),
        None,
    )
    .unwrap();
    let tar = tar_with_legacy_name(GBK_UNICODE_NAME, b"hello");
    let mut pipe = pipe;
    pipe.write(&tar).unwrap();
    pipe.finish().unwrap();

    let mut reader = TarGzFormat.open(&archive, &open_ctx()).unwrap();
    assert_eq!(reader.len(), 1);
    let meta = reader.entry(EntryId(0)).unwrap();
    #[cfg(windows)]
    {
        let codepage = host_ansi_code_page();
        assert_eq!(meta.path.as_str(), ansi_decode(GBK_UNICODE_NAME, codepage));
    }
    #[cfg(not(windows))]
    {
        assert_eq!(meta.path.as_str(), CP437_UNICODE_NAME);
    }
    let stream = reader.open_entry(EntryId(0)).unwrap();
    assert_eq!(read_all(stream), b"hello");
}

#[test]
fn decoded_legacy_name_passes_the_windows_safety_pipeline() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("gbk-safe.tar");
    fs::write(&archive, tar_with_legacy_name(GBK_UNICODE_NAME, b"hello")).unwrap();

    let reader = TarFormat.open(&archive, &open_ctx()).unwrap();
    let meta = reader.entry(EntryId(0)).unwrap();
    let safe = tuckvyn_security::SafeRelPath::sanitize(meta.path.as_str())
        .expect("decoded legacy name must pass the Windows name safety rules");
    #[cfg(windows)]
    {
        let codepage = host_ansi_code_page();
        assert_eq!(safe.as_str(), ansi_decode(GBK_UNICODE_NAME, codepage));
    }
    #[cfg(not(windows))]
    {
        assert_eq!(safe.as_str(), CP437_UNICODE_NAME);
    }

    // Bandizip cannot encode every character in the host code page: for the
    // acceptance fixture `unicode-你好-世界-日本語-Ελληνικά.txt` it writes a
    // literal `?` for `ά` (GBK has no mapping). That byte is legal in GBK but
    // the resulting name is invalid on Windows, so extraction *must* refuse it;
    // this test documents that legitimate rejection (the archive itself cannot
    // round-trip that name).
    assert!(
        tuckvyn_security::SafeRelPath::sanitize("unicode-你好-世界-日本語-Ελληνικ?.txt").is_err(),
        "a literal '?' in a name is not a valid Windows file name"
    );
}

// ---------------------------------------------------------------------------
// Writing: non-ASCII names must always carry a PAX path record
// ---------------------------------------------------------------------------

#[test]
fn non_ascii_names_are_written_with_pax_path_records() {
    let dir = tempfile::tempdir().unwrap();
    let src = write_file(dir.path(), "payload.txt", b"data");
    let archive = dir.path().join("names.tar");
    let tmp = tmp_path(dir.path(), "names.tar");
    let ctx = create_ctx(&tmp);
    let mut writer = TarFormat
        .create(&archive, &CreateSpec::new(FormatId::Tar), &ctx)
        .unwrap();
    for name in ["报告.txt", "é.txt", "plain.txt"] {
        writer
            .add(
                AddSource::with_arcname(&src, ArchPath::from_utf8(name)),
                AddSpec::default(),
            )
            .unwrap();
    }
    let summary = writer.finish().unwrap();
    fs::rename(&tmp, &archive).unwrap();
    assert_eq!(summary.entries, 3);

    let raw = fs::read(&archive).unwrap();
    let pax_headers = raw.windows(9).filter(|w| *w == b"PaxHeader").count();
    assert_eq!(
        pax_headers, 2,
        "each non-ASCII name needs its own UTF-8 PAX path record, ASCII must not"
    );
    assert!(
        raw.windows(6).any(|w| w == b" path="),
        "PAX record payload should carry a path= key"
    );

    let mut reader = TarFormat.open(&archive, &open_ctx()).unwrap();
    let names: Vec<String> = reader
        .iter_entries()
        .map(|entry| entry.unwrap().path.as_str().to_string())
        .collect();
    assert_eq!(names, ["报告.txt", "é.txt", "plain.txt"]);
}

#[test]
fn ascii_names_do_not_emit_pax_records() {
    let dir = tempfile::tempdir().unwrap();
    let src = write_file(dir.path(), "payload.txt", b"data");
    let archive = dir.path().join("ascii.tar");
    let tmp = tmp_path(dir.path(), "ascii.tar");
    let ctx = create_ctx(&tmp);
    let mut writer = TarFormat
        .create(&archive, &CreateSpec::new(FormatId::Tar), &ctx)
        .unwrap();
    writer
        .add(
            AddSource::with_arcname(&src, ArchPath::from_utf8("docs/readme.txt")),
            AddSpec::default(),
        )
        .unwrap();
    writer.finish().unwrap();
    fs::rename(&tmp, &archive).unwrap();

    let raw = fs::read(&archive).unwrap();
    assert_eq!(raw.windows(9).filter(|w| *w == b"PaxHeader").count(), 0);
    assert!(!raw.windows(9).any(|w| w == b"././@PaxH"));
}

fn read_all(mut stream: Box<dyn tuckvyn_core::EntryStream + '_>) -> Vec<u8> {
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut stream, &mut out).unwrap();
    out
}
