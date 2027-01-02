//! Integration tests for the read-only LZ4 frame single-stream format.
//!
//! External samples in `tests/fixtures/lz4` were produced with the reference
//! CLI (`lz4 v1.10.0`): default flags (independent blocks + content checksum),
//! `--no-frame-crc`, `--content-size`, `-BX` (block checksums), `-B4/-B5/-B7`
//! (block maximum sizes), `-9 --no-frame-crc` (HC blocks) and `-l` (obsolete
//! legacy format, which must be rejected as unsupported).
//!
//! Everything else is generated in-test through `lz4_flex`'s frame encoder
//! with explicit frame flags; the provider-backed frames go through
//! `HpCodec` (`tuckvyn-codec-common`), the same backend the CLI uses.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lz4_flex::frame::{BlockMode, BlockSize, FrameEncoder, FrameInfo};
use tuckvyn_codec::{CodecProvider, CreateCtx, FormatFactory, OpenCtx};
use tuckvyn_codec_hp::HpCodec;
use tuckvyn_core::{
    ArchiveError, ArchiveReader, CountingTestSink, CreateSpec, EntryId, EntryKind, EntryStream,
    FormatId, Method, ProbeScore,
};
use tuckvyn_format_stream::Lz4Format;

const LZ4_MAGIC: [u8; 4] = [0x04, 0x22, 0x4D, 0x18];
const LZ4_LEGACY_MAGIC: [u8; 4] = [0x02, 0x21, 0x4C, 0x18];
const CORRUPT_CODE: &str = "E_CORRUPT_ARCHIVE";
const UNSUPPORTED_FEATURE_CODE: &str = "E_UNSUPPORTED_FEATURE";

fn provider() -> Arc<dyn CodecProvider> {
    Arc::new(HpCodec)
}

fn open_ctx() -> OpenCtx {
    OpenCtx {
        password: None,
        read_only: true,
        codec: provider(),
        decode_hint: None,
    }
}

/// Deterministic xorshift64 byte stream (incompressible enough for LZ4).
fn xorshift_bytes(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.push((x >> 24) as u8);
    }
    out
}

/// Compress through the codec provider (the path the application uses).
fn compress_via_provider(data: &[u8]) -> Vec<u8> {
    let mut enc = provider()
        .lz4_frame_encoder()
        .expect("HP codec exposes the pure-Rust LZ4 frame encoder");
    enc.write_all(data).unwrap();
    enc.finish().unwrap();
    let mut out = Vec::new();
    enc.read_to_end(&mut out).unwrap();
    out
}

/// Build an LZ4 frame with explicit flags using the reference frame encoder.
fn frame_with(data: &[u8], info: FrameInfo) -> Vec<u8> {
    let mut enc = FrameEncoder::with_frame_info(info, Vec::new());
    enc.write_all(data).unwrap();
    enc.finish().unwrap()
}

fn write_file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn open(path: &Path) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
    Lz4Format.open(path, &open_ctx())
}

/// Open and expect an error, without requiring `Debug` on the reader.
fn open_err(path: &Path) -> ArchiveError {
    match open(path) {
        Err(e) => e,
        Ok(_) => panic!("open unexpectedly succeeded: {}", path.display()),
    }
}

/// Map a read error into an archive error the same way the app layer does:
/// integrity failures (`InvalidData` / `UnexpectedEof`) are corruption.
fn read_error_to_archive(e: io::Error) -> ArchiveError {
    match e.kind() {
        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => ArchiveError::CorruptArchive {
            detail: e.to_string(),
        },
        _ => ArchiveError::Io(e),
    }
}

fn read_all(stream: &mut dyn EntryStream) -> Result<Vec<u8>, ArchiveError> {
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => return Ok(out),
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(read_error_to_archive(e)),
        }
    }
}

fn extract(reader: &mut dyn ArchiveReader) -> Result<Vec<u8>, ArchiveError> {
    let mut stream = reader.open_entry(EntryId(0))?;
    read_all(stream.as_mut())
}

fn extract_path(path: &Path) -> Result<Vec<u8>, ArchiveError> {
    let mut reader = open(path)?;
    extract(reader.as_mut())
}

/// Assert the error is corruption with a stable `E_CORRUPT_*` code.
fn assert_corrupt(err: &ArchiveError) -> String {
    assert!(
        matches!(err, ArchiveError::CorruptArchive { .. }),
        "expected CorruptArchive, got {err:?}"
    );
    let code = err.code().as_str().to_string();
    assert!(
        code.starts_with("E_CORRUPT_"),
        "expected an E_CORRUPT_* code, got {code} ({err})"
    );
    code
}

/// A sample is corrupt if opening fails with corruption, or if extraction or
/// the integrity test fail with corruption. Any other outcome fails the test.
fn assert_sample_corrupt(path: &Path, what: &str) {
    match open(path) {
        Err(e) => {
            assert_corrupt(&e);
        }
        Ok(mut reader) => {
            let e = match extract(reader.as_mut()) {
                Err(e) => e,
                Ok(_) => panic!("{what}: truncated/corrupt stream decoded successfully"),
            };
            assert_eq!(assert_corrupt(&e), CORRUPT_CODE, "{what}: extract");
            let mut sink = CountingTestSink::default();
            let e = reader
                .test(&mut sink)
                .expect_err(&format!("{what}: test() accepted a corrupt stream"));
            assert_corrupt(&e);
            assert_eq!(sink.ok, 0, "{what}");
            assert_eq!(sink.failed, 1, "{what}");
        }
    }
}

fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("lz4")
        .join(name);
    fs::read(&path).unwrap_or_else(|e| panic!("read fixture {}: {e}", path.display()))
}

/// Length in bytes of the standard frame header at the start of `frame`
/// (magic + FLG + BD + optional content size / dictionary id + HC).
fn lz4_header_len(frame: &[u8]) -> usize {
    assert_eq!(&frame[..4], &LZ4_MAGIC);
    let flg = frame[4];
    let mut len = 4 + 2;
    if flg & 0x08 != 0 {
        len += 8; // content size
    }
    if flg & 0x01 != 0 {
        len += 4; // dictionary id
    }
    len + 1 // header checksum
}

fn text_payload() -> Vec<u8> {
    "tuckvyn lz4 frame: the quick brown fox jumps over the lazy dog 0123456789\n"
        .repeat(4000)
        .into_bytes()
}

/// ~2.2 MB mixing compressible text runs and incompressible random runs, so
/// multi-block frames contain both compressed and stored blocks.
fn large_payload() -> Vec<u8> {
    let text =
        "tuckvyn large lz4 payload block, line of repeated text for compression.\n".repeat(3000);
    let mut large = Vec::new();
    for i in 0..6u64 {
        large.extend_from_slice(text.as_bytes());
        large.extend_from_slice(&xorshift_bytes(150_000, 0x9E37_79B9_7F4A_7C15 ^ i));
    }
    large
}

// ---------------------------------------------------------------------------
// Round trips through the provider codec: text / random / empty / large
// ---------------------------------------------------------------------------

#[test]
fn roundtrips_text_random_empty_and_large_payloads() {
    let dir = tempfile::tempdir().unwrap();
    let text = text_payload();
    let random = xorshift_bytes(150_000, 0x1234_5678_9ABC_DEF0);
    let empty: Vec<u8> = Vec::new();
    let large = large_payload();
    assert!(large.len() > 2_000_000, "large payload must be multi-MB");

    let cases: [(&str, &[u8]); 4] = [
        ("text", &text),
        ("random", &random),
        ("empty", &empty),
        ("large", &large),
    ];
    for (label, payload) in cases {
        let frame = compress_via_provider(payload);
        assert_eq!(&frame[..4], &LZ4_MAGIC, "{label}: standard frame magic");
        let file_name = format!("{label}.lz4");
        let path = write_file(dir.path(), &file_name, &frame);

        // Empty payload: only magic + header + end mark + content checksum.
        if payload.is_empty() {
            assert!(
                frame.len() < 64,
                "empty frame should be tiny: {}",
                frame.len()
            );
        }

        let mut reader = open(&path).unwrap_or_else(|e| panic!("{label}: open failed: {e}"));
        assert_eq!(reader.format(), FormatId::Lz4);
        let caps = reader.capabilities();
        assert!(caps.can_read);
        assert!(!caps.can_write);
        assert_eq!(caps.read_methods, [Method::Lz4]);
        assert!(caps.write_methods.is_empty());
        assert!(!caps.supports_aes256_write);
        assert_eq!(reader.len(), 1);
        assert!(!reader.is_empty());

        // One entry: the stream name with the .lz4 suffix removed.
        let entries: Vec<_> = reader
            .iter_entries()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(entries.len(), 1);
        let meta = &entries[0];
        assert_eq!(meta.id, EntryId(0));
        assert_eq!(meta.path.as_str(), label);
        assert!(matches!(meta.kind, EntryKind::File), "{label}: entry kind");
        assert_eq!(meta.size, None, "uncompressed size is not known up front");
        assert_eq!(meta.compressed_size, Some(frame.len() as u64));
        assert_eq!(meta.method.as_deref(), Some("lz4"));
        assert_eq!(meta.crc32, None);
        assert_eq!(meta.encrypted, None);
        assert!(meta.mtime.is_none());
        assert_eq!(reader.entry(EntryId(0)).unwrap().path.as_str(), label);
        // Single-entry archive: only EntryId(0) exists.
        assert!(matches!(reader.entry(EntryId(1)), Err(ArchiveError::Io(_))));
        assert!(reader.open_entry(EntryId(1)).is_err());

        // Streaming read, chunked by the 4 KiB test buffer.
        let got = {
            let mut stream = reader.open_entry(EntryId(0)).unwrap();
            assert_eq!(stream.meta().path.as_str(), label);
            read_all(stream.as_mut()).unwrap_or_else(|e| panic!("{label}: extract: {e}"))
        };
        assert_eq!(got.len(), payload.len(), "{label}: length");
        assert!(got == *payload, "{label}: payload bytes differ");

        // Integrity check (`tuckvyn test`) sees the same bytes.
        let mut sink = CountingTestSink::default();
        reader
            .test(&mut sink)
            .unwrap_or_else(|e| panic!("{label}: test failed: {e}"));
        assert_eq!(sink.ok, 1);
        assert_eq!(sink.failed, 0);
        assert_eq!(sink.bytes, payload.len() as u64);

        // Reading is repeatable on a fresh reader (and on the same reader).
        assert!(extract(reader.as_mut()).unwrap() == *payload);
        let mut again = open(&path).unwrap();
        assert!(extract(again.as_mut()).unwrap() == *payload);
    }
}

// ---------------------------------------------------------------------------
// Frame-flag combinations built with the reference encoder
// ---------------------------------------------------------------------------

#[test]
fn explicit_frame_flags_all_decode_correctly() {
    let dir = tempfile::tempdir().unwrap();
    let text = text_payload(); // ~312 KiB -> 5 blocks at 64 KiB
    let random = xorshift_bytes(70_000, 7);
    let empty: Vec<u8> = Vec::new();
    let n = text.len() as u64;

    struct Variant {
        name: &'static str,
        info: FrameInfo,
        payload: &'static str, // "text" | "random" | "empty"
    }
    let variants = [
        Variant {
            name: "default-no-checksums",
            info: FrameInfo::new().block_size(BlockSize::Max64KB),
            payload: "text",
        },
        Variant {
            name: "independent-csize-64k-bx-cc",
            info: FrameInfo::new()
                .block_size(BlockSize::Max64KB)
                .block_mode(BlockMode::Independent)
                .block_checksums(true)
                .content_checksum(true)
                .content_size(Some(n)),
            payload: "text",
        },
        Variant {
            name: "linked-csize-64k-bx-cc",
            info: FrameInfo::new()
                .block_size(BlockSize::Max64KB)
                .block_mode(BlockMode::Linked)
                .block_checksums(true)
                .content_checksum(true)
                .content_size(Some(n)),
            payload: "text",
        },
        Variant {
            name: "linked-256k-bx",
            info: FrameInfo::new()
                .block_size(BlockSize::Max256KB)
                .block_mode(BlockMode::Linked)
                .block_checksums(true),
            payload: "text",
        },
        Variant {
            name: "block-1m",
            info: FrameInfo::new().block_size(BlockSize::Max1MB),
            payload: "text",
        },
        Variant {
            name: "block-4m-csize",
            info: FrameInfo::new()
                .block_size(BlockSize::Max4MB)
                .content_size(Some(n)),
            payload: "text",
        },
        Variant {
            name: "random-64k-bx-cc-csize",
            info: FrameInfo::new()
                .block_size(BlockSize::Max64KB)
                .block_checksums(true)
                .content_checksum(true)
                .content_size(Some(random.len() as u64)),
            payload: "random",
        },
        Variant {
            name: "empty-cc-csize",
            info: FrameInfo::new()
                .content_checksum(true)
                .content_size(Some(0)),
            payload: "empty",
        },
    ];

    for v in variants {
        let payload = match v.payload {
            "text" => &text,
            "random" => &random,
            _ => &empty,
        };
        let frame = frame_with(payload, v.info);
        let path = write_file(dir.path(), &format!("{}.lz4", v.name), &frame);

        let mut reader = open(&path).unwrap_or_else(|e| panic!("{}: open: {e}", v.name));
        let got = extract(reader.as_mut()).unwrap_or_else(|e| panic!("{}: extract: {e}", v.name));
        assert!(got == *payload, "{}: payload bytes differ", v.name);
        let mut sink = CountingTestSink::default();
        reader
            .test(&mut sink)
            .unwrap_or_else(|e| panic!("{}: test: {e}", v.name));
        assert_eq!(sink.ok, 1, "{}", v.name);
        assert_eq!(sink.bytes, payload.len() as u64, "{}", v.name);
    }
}

// ---------------------------------------------------------------------------
// External reference-CLI samples
// ---------------------------------------------------------------------------

#[test]
fn external_lz4_cli_fixtures_decode() {
    let dir = tempfile::tempdir().unwrap();
    let text = fixture("text.txt");
    let random = fixture("random.bin");
    let mixed = fixture("mixed.bin");
    let empty: Vec<u8> = Vec::new();

    let text_frames = [
        "text.txt.lz4", // default: independent blocks + content checksum
        "text-nocrc.lz4",
        "text-nosize.lz4",
        "text-csize.lz4", // explicit content size field
        "text-bx.lz4",    // block checksums
        "text-b4.lz4",
        "text-b5.lz4",
        "text-b7.lz4",
        "text-hc.lz4", // HC-compressed blocks, no content checksum
    ];
    for name in text_frames {
        assert_cli_fixture(&dir, name, &text);
    }
    for name in ["random.bin.lz4", "random-b4-bx.lz4"] {
        assert_cli_fixture(&dir, name, &random);
    }
    // Linked blocks + block checksums + content checksum, 64 KiB blocks, ~210 KiB.
    assert_cli_fixture(&dir, "mixed-b4-bx-bd.lz4", &mixed);
    // Empty input: a valid frame with no blocks.
    assert_cli_fixture(&dir, "empty.bin.lz4", &empty);

    // The reference CLI can decompress our provider encoder's output with the
    // same bytes; here we cross-check it against the fixture-encoded payload.
    let ours = compress_via_provider(&text);
    let path = write_file(dir.path(), "ours.lz4", &ours);
    assert!(extract_path(&path).unwrap() == text);
}

fn assert_cli_fixture(dir: &tempfile::TempDir, fixture_name: &str, expected: &[u8]) {
    // The single entry is named after the archive file with `.lz4` stripped.
    let entry = fixture_name.strip_suffix(".lz4").unwrap();
    let bytes = fixture(fixture_name);
    let path = write_file(dir.path(), fixture_name, &bytes);
    let mut reader = open(&path).unwrap_or_else(|e| panic!("{fixture_name}: open: {e}"));
    let meta = reader.entry(EntryId(0)).unwrap();
    assert_eq!(meta.path.as_str(), entry, "{fixture_name}: entry name");
    assert_eq!(meta.method.as_deref(), Some("lz4"), "{fixture_name}");
    assert_eq!(
        meta.compressed_size,
        Some(bytes.len() as u64),
        "{fixture_name}: compressed size"
    );
    let got = extract(reader.as_mut()).unwrap_or_else(|e| panic!("{fixture_name}: extract: {e}"));
    assert_eq!(got.len(), expected.len(), "{fixture_name}: length");
    assert!(got == expected, "{fixture_name}: payload bytes differ");
    let mut sink = CountingTestSink::default();
    reader
        .test(&mut sink)
        .unwrap_or_else(|e| panic!("{fixture_name}: test: {e}"));
    assert_eq!(sink.ok, 1, "{fixture_name}");
    assert_eq!(sink.failed, 0, "{fixture_name}");
    assert_eq!(sink.bytes, expected.len() as u64, "{fixture_name}");
}

// ---------------------------------------------------------------------------
// Concatenated frames, skippable frames and trailing garbage
// ---------------------------------------------------------------------------

fn skippable_frame(magic: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = magic.to_le_bytes().to_vec();
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

#[test]
fn concatenated_frames_and_skippable_frames_decode_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let a = "first lz4 frame payload ".repeat(4000).into_bytes();
    let b = "second lz4 frame payload ".repeat(5000).into_bytes();
    let c = xorshift_bytes(70_000, 0xBEEF);
    let empty: Vec<u8> = Vec::new();
    let fa = compress_via_provider(&a);
    let fb = compress_via_provider(&b);
    let fc = compress_via_provider(&c);
    let fe = compress_via_provider(&empty);

    // Frames preceded, separated and followed by skippable frames across the
    // whole 0x184D2A50..=0x184D2A5F magic range.
    let mut stream = Vec::new();
    stream.extend(skippable_frame(0x184D_2A50, b"leading"));
    stream.extend(&fa);
    stream.extend(skippable_frame(0x184D_2A57, b"between-a-b"));
    stream.extend(&fe);
    stream.extend(skippable_frame(0x184D_2A5F, &[]));
    stream.extend(&fb);
    stream.extend(&fc);
    stream.extend(skippable_frame(0x184D_2A5A, &vec![0xAA; 1024]));
    let path = write_file(dir.path(), "concat.lz4", &stream);

    let expected = [a.as_slice(), b.as_slice(), c.as_slice()].concat();
    let mut reader = open(&path).unwrap();
    let got = extract(reader.as_mut()).unwrap();
    assert_eq!(got.len(), expected.len());
    assert!(got == expected);
    let mut sink = CountingTestSink::default();
    reader.test(&mut sink).unwrap();
    assert_eq!(
        (sink.ok, sink.failed, sink.bytes),
        (1, 0, expected.len() as u64)
    );

    // A stream consisting only of skippable frames carries no content.
    let only_skip = [
        skippable_frame(0x184D_2A50, b"x"),
        skippable_frame(0x184D_2A53, b""),
    ]
    .concat();
    let path = write_file(dir.path(), "skip-only.lz4", &only_skip);
    assert_eq!(extract_path(&path).unwrap(), empty);

    // External CLI frames concatenated the way `cat a.lz4 b.lz4` produces.
    let text = fixture("text.txt");
    let random = fixture("random.bin");
    let mut ext = fixture("text.txt.lz4");
    ext.extend(&fixture("empty.bin.lz4"));
    ext.extend(&fixture("random.bin.lz4"));
    let path = write_file(dir.path(), "external-concat.lz4", &ext);
    assert!(extract_path(&path).unwrap() == [text, random].concat());

    // Skippable frame first, then the reference-CLI frame.
    let mut ext = skippable_frame(0x184D_2A50, b"skip me");
    ext.extend(fixture("mixed-b4-bx-bd.lz4"));
    let path = write_file(dir.path(), "skip-then-frame.lz4", &ext);
    assert!(extract_path(&path).unwrap() == fixture("mixed.bin"));
}

#[test]
fn trailing_garbage_after_valid_frames_is_corrupt() {
    let dir = tempfile::tempdir().unwrap();
    let payload = b"payload before trailing garbage ".repeat(500);
    let frame = compress_via_provider(&payload);

    let mut trailing_junk = frame.clone();
    trailing_junk.extend_from_slice(b"junk");
    let mut trailing_zeros = frame.clone();
    trailing_zeros.extend_from_slice(&[0u8; 8]);
    // Only the first 4 bytes of a skippable frame follow the real frame.
    let mut truncated_skip_header = frame.clone();
    truncated_skip_header.extend(&skippable_frame(0x184D_2A50, b"")[..4]);
    // Skippable frame whose declared payload is longer than the file.
    let mut truncated_skip_body = frame.clone();
    truncated_skip_body.extend_from_slice(&[0x50, 0x2A, 0x4D, 0x18]);
    truncated_skip_body.extend_from_slice(&100u32.to_le_bytes());
    truncated_skip_body.extend_from_slice(b"short");
    // Absurd skippable length must not overflow or allocate.
    let mut huge_skip = frame.clone();
    huge_skip.extend_from_slice(&[0x50, 0x2A, 0x4D, 0x18]);
    huge_skip.extend_from_slice(&u32::MAX.to_le_bytes());
    // Truncated second standard frame.
    let mut second_truncated = frame.clone();
    second_truncated.extend(&compress_via_provider(&payload)[..20]);
    // A second frame whose magic is corrupted.
    let mut second_bad_magic = frame.clone();
    second_bad_magic.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF, 0, 0, 0, 0]);

    for (name, bytes) in [
        ("trailing-junk.lz4", trailing_junk),
        ("trailing-zeros.lz4", trailing_zeros),
        ("truncated-skip-header.lz4", truncated_skip_header),
        ("truncated-skip-body.lz4", truncated_skip_body),
        ("huge-skip.lz4", huge_skip),
        ("second-truncated.lz4", second_truncated),
        ("second-bad-magic.lz4", second_bad_magic),
    ] {
        let path = write_file(dir.path(), name, &bytes);
        assert_sample_corrupt(&path, name);
    }
}

// ---------------------------------------------------------------------------
// Magic / header validation and error codes
// ---------------------------------------------------------------------------

#[test]
fn legacy_frame_is_rejected_as_unsupported() {
    let dir = tempfile::tempdir().unwrap();
    // Reference CLI `lz4 -l` output uses the obsolete 0x184C2102 format.
    let legacy = fixture("text-legacy.lz4");
    assert_eq!(&legacy[..4], &LZ4_LEGACY_MAGIC);
    let path = write_file(dir.path(), "legacy.lz4", &legacy);
    let err = open_err(&path);
    assert!(
        matches!(err, ArchiveError::UnsupportedFeature(_)),
        "unexpected: {err:?}"
    );
    assert_eq!(err.code().as_str(), UNSUPPORTED_FEATURE_CODE);

    let mut handcrafted = LZ4_LEGACY_MAGIC.to_vec();
    handcrafted.extend_from_slice(&[0x10, 0x00, 0x00, 0x00]);
    handcrafted.extend_from_slice(&[0x55; 4]);
    let path = write_file(dir.path(), "legacy-handcrafted.lz4", &handcrafted);
    let err = open_err(&path);
    assert!(matches!(err, ArchiveError::UnsupportedFeature(_)));
    assert_eq!(err.code().as_str(), UNSUPPORTED_FEATURE_CODE);

    // The magic decides, not the extension.
    let path = write_file(dir.path(), "legacy.bin", &handcrafted);
    let err = open_err(&path);
    assert_eq!(err.code().as_str(), UNSUPPORTED_FEATURE_CODE);
}

#[test]
fn bad_magic_and_short_files_are_corrupt() {
    let dir = tempfile::tempdir().unwrap();
    // Plain text wearing a .lz4 name.
    let path = write_file(
        dir.path(),
        "garbage.lz4",
        b"this is not an lz4 frame at all",
    );
    let err = open_err(&path);
    assert_eq!(assert_corrupt(&err), CORRUPT_CODE);

    // Magic-only prefix of lengths 0..=3: truncated magic.
    for len in 0..4usize {
        let path = write_file(dir.path(), &format!("prefix{len}.lz4"), &LZ4_MAGIC[..len]);
        let err = open_err(&path);
        assert_eq!(assert_corrupt(&err), CORRUPT_CODE);
    }

    // Right magic, then header truncated before the checksum byte completes:
    // FLG/BD/HC are validated eagerly, so a prefix shorter than the full
    // header (magic + FLG + BD + optional fields + HC) must fail to open.
    let valid = compress_via_provider(&text_payload());
    assert_eq!(&valid[..4], &LZ4_MAGIC);
    let flg = valid[4];
    // The provider encoder uses default flags: no content size, no dictionary.
    assert_eq!(
        flg & 0x0B,
        0,
        "provider frame FLG should carry no size/dict"
    );
    let header_len = 4 + 2 + 1; // magic + FLG + BD + HC
    for len in 4..header_len {
        let path = write_file(dir.path(), &format!("hdr-trunc{len}.lz4"), &valid[..len]);
        match open(&path) {
            Err(e) => {
                assert_eq!(assert_corrupt(&e), CORRUPT_CODE, "header cut at {len}");
            }
            Ok(_) => panic!("header cut at {len} must fail to open"),
        }
    }

    // Garbage in the header area after a correct magic.
    let mut bad_version = valid.clone();
    bad_version[4] = (bad_version[4] & 0x3F) | 0x80; // version 10
    let mut reserved_flg = valid.clone();
    reserved_flg[4] |= 0x02;
    let mut reserved_bd = valid.clone();
    reserved_bd[5] |= 0x80;
    let mut low_bd = valid.clone();
    low_bd[5] = (low_bd[5] & 0xF0) | 0x01;
    let mut bad_blocksize = valid.clone();
    bad_blocksize[5] = (bad_blocksize[5] & 0x8F) | 0x20; // block size id 2 (invalid)
    let mut bad_hc = valid.clone();
    let hc_index = 6;
    bad_hc[hc_index] ^= 0xFF;
    for (name, bytes) in [
        ("bad-version.lz4", bad_version),
        ("reserved-flg.lz4", reserved_flg),
        ("reserved-bd.lz4", reserved_bd),
        ("bd-low-bits.lz4", low_bd),
        ("bad-blocksize-id.lz4", bad_blocksize),
        ("bad-header-checksum.lz4", bad_hc),
    ] {
        let path = write_file(dir.path(), name, &bytes);
        let err = open_err(&path);
        assert_eq!(assert_corrupt(&err), CORRUPT_CODE, "{name}");
    }

    // Magic + a zero-filled body: header validation catches the zero FC/BD.
    let path = write_file(
        dir.path(),
        "zero-body.lz4",
        &[&LZ4_MAGIC[..], &[0u8; 32]].concat(),
    );
    let err = open_err(&path);
    assert_eq!(assert_corrupt(&err), CORRUPT_CODE);
}

#[test]
fn every_truncated_prefix_of_a_valid_frame_is_corrupt() {
    let dir = tempfile::tempdir().unwrap();
    // Mostly incompressible ~600 bytes: a single stored block plus header and
    // end mark, so cuts fall inside the block payload and trailer too.
    let small = xorshift_bytes(600, 0x5EED);
    let full = compress_via_provider(&small);
    assert!(
        full.len() > 600,
        "frame should carry a stored block: {}",
        full.len()
    );

    for cut in 0..full.len() {
        let path = write_file(dir.path(), "cut.lz4", &full[..cut]);
        assert_sample_corrupt(&path, &format!("cut at {cut}/{}", full.len()));
    }

    // A multi-block frame with content size + block and content checksums:
    // sweep every truncation point of the payload section as well.
    let text = text_payload();
    let info = FrameInfo::new()
        .block_size(BlockSize::Max64KB)
        .block_checksums(true)
        .content_checksum(true)
        .content_size(Some(text.len() as u64));
    let full = frame_with(&text, info);
    let header_len = lz4_header_len(&full);
    for cut in 0..full.len() {
        if cut >= header_len && cut % 7 != 0 && cut + 8 < full.len() {
            // Sample the long middle section; all header cuts and the tail are
            // covered exhaustively.
            continue;
        }
        let path = write_file(dir.path(), "cut-multi.lz4", &full[..cut]);
        assert_sample_corrupt(&path, &format!("multi-block cut at {cut}/{}", full.len()));
    }
}

#[test]
fn single_byte_corruption_is_detected_across_the_frame() {
    let dir = tempfile::tempdir().unwrap();
    // Reference CLI default frame: content checksum enabled; every byte from
    // the magic to the trailing content checksum is flipped individually.
    let cli = fixture("text.txt.lz4");
    let cli_text = fixture("text.txt");
    // Sanity: the unmodified frame decodes and matches the fixture plaintext.
    let path = write_file(dir.path(), "cli-clean.lz4", &cli);
    assert!(extract_path(&path).unwrap() == cli_text);

    for index in 0..cli.len() {
        let mut bytes = cli.clone();
        bytes[index] ^= 0xFF;
        let path = write_file(dir.path(), "cli-flip.lz4", &bytes);
        assert_sample_corrupt(&path, &format!("CLI frame byte {index} flipped"));
    }

    // Reference CLI frame with block checksums + content checksum (BX).
    let bx = fixture("text-bx.lz4");
    for index in 0..bx.len() {
        let mut bytes = bx.clone();
        bytes[index] ^= 0xFF;
        let path = write_file(dir.path(), "bx-flip.lz4", &bytes);
        assert_sample_corrupt(&path, &format!("BX frame byte {index} flipped"));
    }

    // Multi-block frame with content size, block checksums and content
    // checksum: flip every byte of the frame once.
    let text = b"corruption sweep payload, repeated for compressibility. ".repeat(120);
    let info = FrameInfo::new()
        .block_size(BlockSize::Max64KB)
        .block_checksums(true)
        .content_checksum(true)
        .content_size(Some(text.len() as u64));
    let frame = frame_with(&text, info);
    assert!(frame.len() > 100);
    let clean = write_file(dir.path(), "clean-checked.lz4", &frame);
    assert!(extract_path(&clean).unwrap() == text);
    for index in 0..frame.len() {
        let mut bytes = frame.clone();
        bytes[index] ^= 0xFF;
        let path = write_file(dir.path(), "flip-checked.lz4", &bytes);
        assert_sample_corrupt(&path, &format!("checked frame byte {index} flipped"));
    }
}

// ---------------------------------------------------------------------------
// Probing, naming and read-only contract
// ---------------------------------------------------------------------------

#[test]
fn probe_capabilities_naming_and_read_only_contract() {
    let dir = tempfile::tempdir().unwrap();
    let payload = b"probe contract payload ".repeat(300);
    let frame = compress_via_provider(&payload);
    let head = &frame[..8];

    // Format identity and capabilities.
    assert_eq!(Lz4Format.id(), FormatId::Lz4);
    let caps = Lz4Format.capabilities();
    assert!(caps.can_read);
    assert!(!caps.can_write);
    assert_eq!(caps.read_methods, [Method::Lz4]);
    assert!(caps.write_methods.is_empty());
    assert!(!caps.supports_aes256_write);
    assert!(!caps.supports_edit);

    // Probe: magic beats extension, extension alone is weak, nothing else.
    let named = write_file(dir.path(), "DATA.TXT.LZ4", &frame);
    assert_eq!(Lz4Format.probe(&named, head), Some(ProbeScore::STRONG));
    let blob = write_file(dir.path(), "blob.bin", &frame);
    assert_eq!(Lz4Format.probe(&blob, head), Some(ProbeScore::MEDIUM));
    let fake = write_file(dir.path(), "fake.lz4", b"not lz4 at all");
    assert_eq!(Lz4Format.probe(&fake, b"not lz4"), Some(ProbeScore::WEAK));
    assert_eq!(Lz4Format.probe(&fake, b""), Some(ProbeScore::WEAK));
    let other = write_file(dir.path(), "blob2.bin", b"not lz4 at all");
    assert_eq!(Lz4Format.probe(&other, b"not lz4"), None);
    // A head shorter than the magic never strong-matches.
    assert_eq!(Lz4Format.probe(&named, &frame[..3]), Some(ProbeScore::WEAK));
    assert_eq!(Lz4Format.probe(&other, &frame[..3]), None);
    // Skippable / legacy magic are not the standard frame magic: only the
    // extension hint identifies them.
    assert_eq!(
        Lz4Format.probe(&fake, &skippable_frame(0x184D_2A50, b"")),
        Some(ProbeScore::WEAK)
    );
    assert_eq!(
        Lz4Format.probe(&fake, &LZ4_LEGACY_MAGIC),
        Some(ProbeScore::WEAK)
    );

    // Entry naming: one .lz4 suffix removed case-insensitively.
    for (file_name, entry_name) in [
        ("DATA.TXT.LZ4", "DATA.TXT"),
        ("data.txt.lz4", "data.txt"),
        ("data.lz4.lz4", "data.lz4"),
        ("noext", "noext"), // magic alone, opened through the factory
        ("MiXeD.Lz4", "MiXeD"),
    ] {
        let path = write_file(dir.path(), file_name, &frame);
        let mut reader = open(&path).unwrap_or_else(|e| panic!("{file_name}: {e}"));
        assert_eq!(reader.entry(EntryId(0)).unwrap().path.as_str(), entry_name);
        assert!(extract(reader.as_mut()).unwrap() == payload);
    }
    // A file named exactly ".lz4" keeps its name (nothing left after stripping).
    let path = write_file(dir.path(), ".lz4", &frame);
    let mut reader = open(&path).unwrap();
    assert_eq!(reader.entry(EntryId(0)).unwrap().path.as_str(), ".lz4");
    assert!(extract(reader.as_mut()).unwrap() == payload);

    // LZ4 writing is out of scope: create() is refused and touches nothing.
    let final_path = dir.path().join("out.lz4");
    let temp_path = dir.path().join("out.lz4.partial");
    let spec = CreateSpec::new(FormatId::Lz4);
    let ctx = CreateCtx {
        temp_path: temp_path.clone(),
        codec: provider(),
    };
    let err = match Lz4Format.create(&final_path, &spec, &ctx) {
        Ok(_) => panic!("LZ4 create must be refused"),
        Err(e) => e,
    };
    assert!(
        matches!(err, ArchiveError::UnsupportedFeature(_)),
        "unexpected: {err:?}"
    );
    assert_eq!(err.code().as_str(), UNSUPPORTED_FEATURE_CODE);
    assert!(!final_path.exists());
    assert!(!temp_path.exists());
}
