//! Integration tests for the ZIP reader/writer.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use tuckvyn_codec::{CodecProvider, CreateCtx, DeflateLevel, FormatFactory, OpenCtx};
use tuckvyn_core::{
    AddSource, AddSpec, ArchPath, ArchiveError, ArchiveReader, ArchiveWriter, CompressionLevel,
    CountingTestSink, CreateSpec, EncryptionKind, EncryptionSpec, EntryId, EntryKind, FormatId,
    Method, MethodChoice, NameEncoding, NameEncodingSource, ProbeScore, SecretBytes, TimeStamp,
    WriteSummary,
};
use tuckvyn_format_zip::ZipFormat;

fn provider() -> std::sync::Arc<dyn CodecProvider> {
    std::sync::Arc::new(tuckvyn_codec_hp::HpCodec)
}

fn open_ctx(password: Option<&str>) -> OpenCtx {
    OpenCtx {
        password: password.map(SecretBytes::from_password),
        read_only: true,
        codec: provider(),
        decode_hint: None,
    }
}

fn create_ctx(tmp: &Path) -> CreateCtx {
    CreateCtx {
        temp_path: tmp.to_path_buf(),
        codec: provider(),
    }
}

fn open_zip(path: &Path, password: Option<&str>) -> Box<dyn ArchiveReader> {
    ZipFormat.open(path, &open_ctx(password)).unwrap()
}

fn write_zip(
    dir: &Path,
    name: &str,
    spec: &CreateSpec,
    f: impl FnOnce(&mut Box<dyn ArchiveWriter>),
) -> (PathBuf, WriteSummary) {
    let tmp = dir.join(format!("{name}.tmp"));
    let archive = dir.join(name);
    let ctx = create_ctx(&tmp);
    let mut w = ZipFormat.create(&tmp, spec, &ctx).unwrap();
    f(&mut w);
    let summary = w.finish().unwrap();
    fs::rename(&tmp, &archive).unwrap();
    (archive, summary)
}

fn read_all(r: &mut Box<dyn ArchiveReader>, id: EntryId) -> Vec<u8> {
    let mut s = r.open_entry(id).unwrap();
    let mut data = Vec::new();
    s.read_to_end(&mut data).unwrap();
    data
}

// ---------------------------------------------------------------------------
// Plain archives
// ---------------------------------------------------------------------------

#[test]
fn plain_zip_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    fs::create_dir_all(src.join("sub")).unwrap();
    let big: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    fs::write(src.join("big.bin"), &big).unwrap();
    fs::write(src.join("hello.txt"), b"123456789").unwrap();
    fs::write(src.join("empty.txt"), b"").unwrap();
    fs::create_dir_all(src.join("empty_dir")).unwrap();
    let unicode = "sub/ünïcode-名字.txt";
    fs::write(src.join(unicode), b"unicode content").unwrap();

    let spec = CreateSpec::new(FormatId::Zip);
    let mt = TimeStamp::new(1_700_000_000, 0);
    let (archive, summary) = write_zip(dir.path(), "plain.zip", &spec, |w| {
        for rel in ["big.bin", "hello.txt", "empty.txt", "empty_dir", unicode] {
            let p = src.join(rel);
            let method = if rel == "hello.txt" {
                Some(Method::Store)
            } else {
                None
            };
            w.add(
                AddSource::with_arcname(&p, ArchPath::from_utf8(rel)),
                AddSpec {
                    method,
                    mtime: Some(mt),
                    ..Default::default()
                },
            )
            .unwrap();
        }
    });
    let expected_bytes = (big.len() as u64 + 9) + "unicode content".len() as u64;

    assert_eq!(summary.entries, 5);
    assert_eq!(summary.bytes_in, expected_bytes);
    assert_eq!(summary.bytes_out, fs::metadata(&archive).unwrap().len());

    let mut r = open_zip(&archive, None);
    assert_eq!(r.format(), FormatId::Zip);
    assert_eq!(r.len(), 5);
    assert!(!r.is_empty());
    assert!(r.capabilities().supports_fast_random_access);

    let metas: Vec<_> = r.iter_entries().map(|e| e.unwrap()).collect();
    assert_eq!(metas.len(), 5);

    // big.bin: deflate entry.
    assert_eq!(metas[0].id, EntryId(0));
    assert_eq!(metas[0].path.display, "big.bin");
    assert!(matches!(metas[0].kind, EntryKind::File));
    assert_eq!(metas[0].size, Some(big.len() as u64));
    assert!(metas[0].compressed_size.unwrap() < big.len() as u64);
    assert_eq!(metas[0].method.as_deref(), Some("deflate"));
    assert_eq!(metas[0].encrypted, None);
    assert_eq!(metas[0].mtime, Some(mt));
    assert_eq!(metas[0].crc32, Some(crc32_ieee(&big)));
    assert_eq!(metas[0].attributes.unix_mode, Some(0o644));

    // hello.txt: stored, known CRC-32.
    assert_eq!(metas[1].path.display, "hello.txt");
    assert_eq!(metas[1].method.as_deref(), Some("store"));
    assert_eq!(metas[1].crc32, Some(0xCBF4_3926));
    assert_eq!(metas[1].size, Some(9));
    assert_eq!(metas[1].compressed_size, Some(9));

    // empty.txt
    assert_eq!(metas[2].path.display, "empty.txt");
    assert_eq!(metas[2].size, Some(0));

    // empty_dir
    assert_eq!(metas[3].path.display, "empty_dir/");
    assert!(matches!(metas[3].kind, EntryKind::Dir));
    assert_eq!(metas[3].method.as_deref(), Some("store"));
    assert_eq!(metas[3].attributes.unix_mode, Some(0o755));

    // unicode name
    assert_eq!(metas[4].path.display, unicode);
    assert_eq!(metas[4].path.encoding, NameEncoding::Utf8);
    assert_eq!(metas[4].path.source, NameEncodingSource::FlagUtf8);
    assert_eq!(metas[4].path.raw, unicode.as_bytes().to_vec());

    // Random access reads.
    assert_eq!(read_all(&mut r, EntryId(0)), big);
    assert_eq!(read_all(&mut r, EntryId(1)), b"123456789");
    assert!(read_all(&mut r, EntryId(2)).is_empty());
    assert!(read_all(&mut r, EntryId(3)).is_empty());
    assert_eq!(read_all(&mut r, EntryId(4)), b"unicode content");

    // entry() without mutable borrow.
    assert_eq!(r.entry(EntryId(1)).unwrap().path.display, "hello.txt");
    assert!(r.entry(EntryId(5)).is_err());
    assert!(r.open_entry(EntryId(99)).is_err());

    // Independent owned stream.
    {
        let mut st = r.open_entry_stream(EntryId(1), None).unwrap();
        let mut d = Vec::new();
        st.read_to_end(&mut d).unwrap();
        assert_eq!(d, b"123456789");
        assert_eq!(st.meta().path.display, "hello.txt");
    }

    // Default test() pass validates every entry.
    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!(sink.ok, 5);
    assert_eq!(sink.failed, 0);
    assert_eq!(sink.bytes, expected_bytes);
}

#[test]
fn deflate_archive_level_and_fastest() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("text.txt");
    let content = "the quick brown fox jumps over the lazy dog\n".repeat(200);
    fs::write(&f, &content).unwrap();
    let mut spec = CreateSpec::new(FormatId::Zip);
    spec.level = CompressionLevel::Best;
    let (archive, summary) = write_zip(dir.path(), "level.zip", &spec, |w| {
        w.add(AddSource::new(&f), AddSpec::default()).unwrap();
    });
    assert_eq!(summary.entries, 1);
    assert!(summary.bytes_out < content.len() as u64);
    let mut r = open_zip(&archive, None);
    let m = r.entry(EntryId(0)).unwrap();
    assert_eq!(m.path.display, "text.txt");
    assert_eq!(m.method.as_deref(), Some("deflate"));
    assert_eq!(read_all(&mut r, EntryId(0)), content.as_bytes());
}

// ---------------------------------------------------------------------------
// Crafted archives: data descriptor, ZIP64, CP437, Unicode Path extra
// ---------------------------------------------------------------------------

fn push16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn push32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn push64(v: &mut Vec<u8>, x: u64) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                0xEDB8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// Single stored entry with optional central-directory extra field.
fn build_single_store_zip(
    name: &[u8],
    data: &[u8],
    flags: u16,
    version_made: u16,
    external: u32,
    central_extra: &[u8],
) -> Vec<u8> {
    let crc = crc32_ieee(data);
    let mut out = Vec::new();
    // local header
    push32(&mut out, 0x0403_4b50);
    push16(&mut out, 20);
    push16(&mut out, flags);
    push16(&mut out, 0);
    push16(&mut out, 0);
    push16(&mut out, 0x0021);
    push32(&mut out, crc);
    push32(&mut out, data.len() as u32);
    push32(&mut out, data.len() as u32);
    push16(&mut out, name.len() as u16);
    push16(&mut out, 0);
    out.extend_from_slice(name);
    out.extend_from_slice(data);
    let cd_off = out.len() as u32;
    // central header
    push32(&mut out, 0x0201_4b50);
    push16(&mut out, version_made);
    push16(&mut out, 20);
    push16(&mut out, flags);
    push16(&mut out, 0);
    push16(&mut out, 0);
    push16(&mut out, 0x0021);
    push32(&mut out, crc);
    push32(&mut out, data.len() as u32);
    push32(&mut out, data.len() as u32);
    push16(&mut out, name.len() as u16);
    push16(&mut out, central_extra.len() as u16);
    push16(&mut out, 0);
    push16(&mut out, 0);
    push16(&mut out, 0);
    push32(&mut out, external);
    push32(&mut out, 0);
    out.extend_from_slice(name);
    out.extend_from_slice(central_extra);
    let cd_size = out.len() as u32 - cd_off;
    // EOCD
    push32(&mut out, 0x0605_4b50);
    push16(&mut out, 0);
    push16(&mut out, 0);
    push16(&mut out, 1);
    push16(&mut out, 1);
    push32(&mut out, cd_size);
    push32(&mut out, cd_off);
    push16(&mut out, 0);
    out
}

#[test]
fn data_descriptor_is_read_via_central_directory() {
    let dir = tempfile::tempdir().unwrap();
    let data = b"hello descriptor world\n";
    let p = provider();
    let mut enc = p
        .deflate_encoder(DeflateLevel::from_compression_level(
            CompressionLevel::Normal,
        ))
        .unwrap();
    use std::io::Write;
    enc.write_all(data).unwrap();
    enc.finish().unwrap();
    let mut comp = Vec::new();
    enc.read_to_end(&mut comp).unwrap();
    let crc = crc32_ieee(data);
    let name = b"desc.txt";

    let mut out = Vec::new();
    // local header with data-descriptor flag and zeroed crc/sizes
    push32(&mut out, 0x0403_4b50);
    push16(&mut out, 20);
    push16(&mut out, 0x0008); // bit 3 + utf8
    push16(&mut out, 8);
    push16(&mut out, 0);
    push16(&mut out, 0x0021);
    push32(&mut out, 0);
    push32(&mut out, 0);
    push32(&mut out, 0);
    push16(&mut out, name.len() as u16);
    push16(&mut out, 0);
    out.extend_from_slice(name);
    out.extend_from_slice(&comp);
    // data descriptor with signature
    push32(&mut out, 0x0807_4b50);
    push32(&mut out, crc);
    push32(&mut out, comp.len() as u32);
    push32(&mut out, data.len() as u32);
    let cd_off = out.len() as u32;
    // central directory with the real values
    push32(&mut out, 0x0201_4b50);
    push16(&mut out, 20);
    push16(&mut out, 20);
    push16(&mut out, 0x0008);
    push16(&mut out, 8);
    push16(&mut out, 0);
    push16(&mut out, 0x0021);
    push32(&mut out, crc);
    push32(&mut out, comp.len() as u32);
    push32(&mut out, data.len() as u32);
    push16(&mut out, name.len() as u16);
    push16(&mut out, 0);
    push16(&mut out, 0);
    push16(&mut out, 0);
    push16(&mut out, 0);
    push32(&mut out, 0);
    push32(&mut out, 0);
    out.extend_from_slice(name);
    let cd_size = out.len() as u32 - cd_off;
    // EOCD
    push32(&mut out, 0x0605_4b50);
    push16(&mut out, 0);
    push16(&mut out, 0);
    push16(&mut out, 1);
    push16(&mut out, 1);
    push32(&mut out, cd_size);
    push32(&mut out, cd_off);
    push16(&mut out, 0);

    let path = dir.path().join("desc.zip");
    fs::write(&path, &out).unwrap();
    let mut r = open_zip(&path, None);
    assert_eq!(r.len(), 1);
    let m = r.entry(EntryId(0)).unwrap();
    assert_eq!(m.path.display, "desc.txt");
    assert_eq!(m.method.as_deref(), Some("deflate"));
    assert_eq!(m.crc32, Some(crc));
    assert_eq!(read_all(&mut r, EntryId(0)), data);
    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!((sink.ok, sink.failed), (1, 0));
}

#[test]
fn crafted_zip64_archive_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let name = b"z64.txt";
    let data = b"zip64 works";
    let crc = crc32_ieee(data);
    let mut out = Vec::new();
    // local header with 0xFFFFFFFF sizes and ZIP64 extra
    push32(&mut out, 0x0403_4b50);
    push16(&mut out, 45);
    push16(&mut out, 0x0800);
    push16(&mut out, 0);
    push16(&mut out, 0);
    push16(&mut out, 0x0021);
    push32(&mut out, crc);
    push32(&mut out, 0xFFFF_FFFF);
    push32(&mut out, 0xFFFF_FFFF);
    push16(&mut out, name.len() as u16);
    push16(&mut out, 20); // zip64 extra: id(2)+size(2)+16
    out.extend_from_slice(name);
    push16(&mut out, 0x0001);
    push16(&mut out, 16);
    push64(&mut out, data.len() as u64); // uncompressed
    push64(&mut out, data.len() as u64); // compressed
    out.extend_from_slice(data);
    let cd_off = out.len() as u64;
    // central directory: sizes and offset all sentinel, 3 ZIP64 fields
    push32(&mut out, 0x0201_4b50);
    push16(&mut out, 0); // version made by (DOS)
    push16(&mut out, 45);
    push16(&mut out, 0x0800);
    push16(&mut out, 0);
    push16(&mut out, 0);
    push16(&mut out, 0x0021);
    push32(&mut out, crc);
    push32(&mut out, 0xFFFF_FFFF);
    push32(&mut out, 0xFFFF_FFFF);
    push16(&mut out, name.len() as u16);
    push16(&mut out, 28); // zip64 extra: id+size+24
    push16(&mut out, 0);
    push16(&mut out, 0);
    push16(&mut out, 0);
    push32(&mut out, 0);
    push32(&mut out, 0xFFFF_FFFF);
    out.extend_from_slice(name);
    push16(&mut out, 0x0001);
    push16(&mut out, 24);
    push64(&mut out, data.len() as u64);
    push64(&mut out, data.len() as u64);
    push64(&mut out, 0);
    let cd_size = out.len() as u64 - cd_off;
    // ZIP64 EOCD record
    let z64_off = out.len() as u64;
    push32(&mut out, 0x0606_4b50);
    push64(&mut out, 44);
    push16(&mut out, 45);
    push16(&mut out, 45);
    push32(&mut out, 0);
    push32(&mut out, 0);
    push64(&mut out, 1);
    push64(&mut out, 1);
    push64(&mut out, cd_size);
    push64(&mut out, cd_off);
    // locator
    push32(&mut out, 0x0706_4b50);
    push32(&mut out, 0);
    push64(&mut out, z64_off);
    push32(&mut out, 1);
    // EOCD with sentinels
    push32(&mut out, 0x0605_4b50);
    push16(&mut out, 0);
    push16(&mut out, 0);
    push16(&mut out, 0xFFFF);
    push16(&mut out, 0xFFFF);
    push32(&mut out, 0xFFFF_FFFF);
    push32(&mut out, 0xFFFF_FFFF);
    push16(&mut out, 0);

    let path = dir.path().join("z64.zip");
    fs::write(&path, &out).unwrap();
    let mut r = open_zip(&path, None);
    assert_eq!(r.len(), 1);
    let m = r.entry(EntryId(0)).unwrap();
    assert_eq!(m.path.display, "z64.txt");
    assert_eq!(m.size, Some(data.len() as u64));
    assert_eq!(m.compressed_size, Some(data.len() as u64));
    assert_eq!(m.method.as_deref(), Some("store"));
    assert_eq!(read_all(&mut r, EntryId(0)), data);
}

#[test]
fn zip64_many_entries_written_and_read() {
    let dir = tempfile::tempdir().unwrap();
    let empty = dir.path().join("e.bin");
    fs::write(&empty, b"").unwrap();
    let spec = CreateSpec::new(FormatId::Zip);
    let mt = TimeStamp::new(1_700_000_000, 0);
    let (archive, summary) = write_zip(dir.path(), "many.zip", &spec, |w| {
        for i in 0..66_000u32 {
            w.add(
                AddSource::with_arcname(&empty, ArchPath::from_utf8(format!("e/{i:05}.txt"))),
                AddSpec {
                    method: Some(Method::Store),
                    mtime: Some(mt),
                    ..Default::default()
                },
            )
            .unwrap();
        }
    });
    assert_eq!(summary.entries, 66_000);
    let bytes = fs::read(&archive).unwrap();
    assert!(bytes.windows(4).any(|w| w == 0x0606_4b50u32.to_le_bytes()));
    assert!(bytes.windows(4).any(|w| w == 0x0706_4b50u32.to_le_bytes()));
    // Classic EOCD uses saturated counts.
    let eocd = &bytes[bytes.len() - 22..];
    assert_eq!(u16::from_le_bytes([eocd[8], eocd[9]]), 0xFFFF);
    assert_eq!(u16::from_le_bytes([eocd[10], eocd[11]]), 0xFFFF);

    let mut r = open_zip(&archive, None);
    assert_eq!(r.len(), 66_000);
    assert_eq!(r.entry(EntryId(0)).unwrap().path.display, "e/00000.txt");
    assert_eq!(
        r.entry(EntryId(65_999)).unwrap().path.display,
        "e/65999.txt"
    );
    assert_eq!(r.entry(EntryId(33_333)).unwrap().size, Some(0));
    assert!(
        r.open_entry(EntryId(65_999))
            .unwrap()
            .read_to_end(&mut Vec::new())
            .unwrap()
            == 0
    );
    assert!(r.entry(EntryId(66_000)).is_err());
}

#[test]
fn cp437_and_unicode_path_extra() {
    let dir = tempfile::tempdir().unwrap();
    let name = [0x82u8, b'.', b't', b'x', b't'];

    // Plain CP437 name without the UTF-8 flag.
    let path = dir.path().join("cp437.zip");
    fs::write(
        &path,
        build_single_store_zip(&name, b"legacy", 0x0000, 0x0014, 0, &[]),
    )
    .unwrap();
    let mut r = open_zip(&path, None);
    let m = r.entry(EntryId(0)).unwrap();
    assert_eq!(m.path.display, "é.txt");
    assert_eq!(m.path.raw, name.to_vec());
    assert_eq!(m.path.encoding, NameEncoding::Cp437);
    assert_eq!(m.path.source, NameEncodingSource::FallbackCp437);
    assert_eq!(read_all(&mut r, EntryId(0)), b"legacy");

    // Unicode Path extra overrides the legacy name.
    let unicode = "日本語.txt";
    let mut extra = Vec::new();
    push16(&mut extra, 0x7075);
    push16(&mut extra, 5 + unicode.len() as u16);
    extra.push(1);
    push32(&mut extra, crc32_ieee(&name));
    extra.extend_from_slice(unicode.as_bytes());
    let path2 = dir.path().join("uni.zip");
    fs::write(
        &path2,
        build_single_store_zip(&name, b"uni", 0x0000, 0x0014, 0, &extra),
    )
    .unwrap();
    let mut r = open_zip(&path2, None);
    let m = r.entry(EntryId(0)).unwrap();
    assert_eq!(m.path.display, unicode);
    assert_eq!(m.path.raw, name.to_vec());
    assert_eq!(m.path.encoding, NameEncoding::Utf8);
    assert_eq!(m.path.source, NameEncodingSource::Auto { confidence: 100 });
    assert_eq!(read_all(&mut r, EntryId(0)), b"uni");

    // DOS-created directory entry (no Unix mode).
    let path3 = dir.path().join("dosdir.zip");
    fs::write(
        &path3,
        build_single_store_zip(b"dir/", b"", 0x0000, 0x0014, 0x10, &[]),
    )
    .unwrap();
    let mut r = open_zip(&path3, None);
    let m = r.entry(EntryId(0)).unwrap();
    assert!(matches!(m.kind, EntryKind::Dir));
    assert_eq!(m.attributes.unix_mode, None);
    assert_eq!(m.attributes.dos, Some(0x10));
    assert!(read_all(&mut r, EntryId(0)).is_empty());
}

// ---------------------------------------------------------------------------
// Encryption
// ---------------------------------------------------------------------------

#[test]
fn zipcrypto_roundtrip_and_password_errors() {
    let dir = tempfile::tempdir().unwrap();
    let f1 = dir.path().join("secret.txt");
    let content = b"the quick brown fox jumps over the lazy dog, repeatedly. ".repeat(10);
    fs::write(&f1, &content).unwrap();
    let f2 = dir.path().join("stored.txt");
    let stored = b"stored-secret-payload";
    fs::write(&f2, stored).unwrap();
    let mut spec = CreateSpec::new(FormatId::Zip);
    spec.encrypt = Some(EncryptionSpec {
        kind: EncryptionKind::ZipCrypto,
        password: SecretBytes::from_password("secret"),
    });
    let (archive, _summary) = write_zip(dir.path(), "zc.zip", &spec, |w| {
        w.add(AddSource::new(&f1), AddSpec::default()).unwrap();
        w.add(
            AddSource::new(&f2),
            AddSpec {
                method: Some(Method::Store),
                ..Default::default()
            },
        )
        .unwrap();
    });
    let raw = fs::read(&archive).unwrap();
    assert!(!raw.windows(stored.len()).any(|window| window == stored));

    // Correct password.
    let mut r = open_zip(&archive, Some("secret"));
    assert_eq!(r.len(), 2);
    let m0 = r.entry(EntryId(0)).unwrap();
    assert_eq!(m0.encrypted, Some(EncryptionKind::ZipCrypto));
    assert_eq!(m0.method.as_deref(), Some("deflate"));
    assert_eq!(read_all(&mut r, EntryId(0)), content);
    let m1 = r.entry(EntryId(1)).unwrap();
    assert_eq!(m1.encrypted, Some(EncryptionKind::ZipCrypto));
    assert_eq!(m1.method.as_deref(), Some("store"));
    assert_eq!(read_all(&mut r, EntryId(1)), stored);
    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!((sink.ok, sink.failed), (2, 0));
    assert_eq!(sink.bytes, (content.len() + stored.len()) as u64);

    // No password: metadata is readable, data is not.
    let mut r = open_zip(&archive, None);
    assert_eq!(
        r.entry(EntryId(0)).unwrap().encrypted,
        Some(EncryptionKind::ZipCrypto)
    );
    let err = r.open_entry(EntryId(0)).err().unwrap();
    assert!(matches!(err, ArchiveError::PasswordRequired), "{err}");
    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!((sink.ok, sink.failed), (0, 2));
    // A password can be supplied per stream.
    let mut st = r
        .open_entry_stream(EntryId(1), Some(SecretBytes::from_password("secret")))
        .unwrap();
    let mut d = Vec::new();
    st.read_to_end(&mut d).unwrap();
    assert_eq!(d, stored);

    // Wrong password: the check byte catches it (1/256 false-accept rate falls
    // through to the CRC check, so both errors are acceptable).
    let mut r = open_zip(&archive, Some("wrong"));
    let err = r.open_entry(EntryId(0)).err().unwrap();
    assert!(
        matches!(
            err,
            ArchiveError::WrongPassword | ArchiveError::CorruptArchive { .. }
        ),
        "{err}"
    );
}

fn write_aes_archive(
    dir: &Path,
    kind: EncryptionKind,
    password: &str,
) -> (PathBuf, Vec<u8>, Vec<u8>) {
    let f1 = dir.join("aes.txt");
    let content: Vec<u8> = "AES encrypted payload ".repeat(250).into_bytes();
    fs::write(&f1, &content).unwrap();
    let f2 = dir.join("aesstore.bin");
    let stored = b"stored-secret-payload".to_vec();
    fs::write(&f2, &stored).unwrap();
    let mut spec = CreateSpec::new(FormatId::Zip);
    spec.encrypt = Some(EncryptionSpec {
        kind,
        password: SecretBytes::from_password(password),
    });
    let (archive, _summary) = write_zip(dir, "aes.zip", &spec, |w| {
        w.add(AddSource::new(&f1), AddSpec::default()).unwrap();
        w.add(
            AddSource::new(&f2),
            AddSpec {
                method: Some(Method::Store),
                ..Default::default()
            },
        )
        .unwrap();
    });
    (archive, content, stored)
}

fn aes_roundtrip(kind: EncryptionKind) {
    let dir = tempfile::tempdir().unwrap();
    let password = "correct horse battery staple";
    let (archive, content, stored) = write_aes_archive(dir.path(), kind, password);
    let raw = fs::read(&archive).unwrap();
    // Local header of entry 0: method field is 99 (AES), encrypted flag set.
    assert_eq!(u16::from_le_bytes([raw[8], raw[9]]), 99);
    assert_ne!(
        u16::from_le_bytes([raw[6], raw[7]]) & 0x0001,
        0,
        "encrypted flag must be set"
    );
    assert!(
        !raw.windows(stored.len())
            .any(|window| window == stored.as_slice())
    );

    let mut r = open_zip(&archive, Some(password));
    assert_eq!(r.len(), 2);
    let m0 = r.entry(EntryId(0)).unwrap();
    assert_eq!(m0.encrypted, Some(kind));
    assert_eq!(m0.method.as_deref(), Some("deflate"));
    assert_eq!(m0.crc32, None);
    assert_eq!(m0.size, Some(content.len() as u64));
    let m1 = r.entry(EntryId(1)).unwrap();
    assert_eq!(m1.encrypted, Some(kind));
    assert_eq!(m1.method.as_deref(), Some("store"));
    assert_eq!(read_all(&mut r, EntryId(0)), content);
    assert_eq!(read_all(&mut r, EntryId(1)), stored);
    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!((sink.ok, sink.failed), (2, 0));

    // No password.
    let mut r = open_zip(&archive, None);
    let err = r.open_entry(EntryId(0)).err().unwrap();
    assert!(matches!(err, ArchiveError::PasswordRequired), "{err}");

    // Wrong password (verifier 2 bytes: almost always WrongPassword, else MAC).
    let mut r = open_zip(&archive, Some("wrong password"));
    let err = r.open_entry(EntryId(0)).err().unwrap();
    assert!(
        matches!(
            err,
            ArchiveError::WrongPassword | ArchiveError::CorruptArchive { .. }
        ),
        "{err}"
    );

    // Layout of entry 0 data: 30-byte local header + name + extra, then
    // salt + verifier + ciphertext + 10-byte MAC.
    let name_len = u16::from_le_bytes([raw[26], raw[27]]) as usize;
    let extra_len = u16::from_le_bytes([raw[28], raw[29]]) as usize;
    let data_off = 30 + name_len + extra_len;

    // Tampered ciphertext fails authentication.
    let mut tampered = raw.clone();
    tampered[data_off + 16 + 2 + 10] ^= 0xFF;
    let bad = dir.path().join("tampered.zip");
    fs::write(&bad, &tampered).unwrap();
    let mut r = open_zip(&bad, Some(password));
    let err = r.open_entry(EntryId(0)).err().unwrap();
    assert!(matches!(err, ArchiveError::CorruptArchive { .. }), "{err}");
    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!((sink.ok, sink.failed), (1, 1));

    // Tampered MAC fails authentication too.
    let r = open_zip(&archive, Some(password));
    let comp_size = r.entry(EntryId(0)).unwrap().compressed_size.unwrap() as usize;
    drop(r);
    let mut tampered = raw.clone();
    tampered[data_off + comp_size - 1] ^= 0xFF;
    fs::write(&bad, &tampered).unwrap();
    let mut r = open_zip(&bad, Some(password));
    let err = r.open_entry(EntryId(0)).err().unwrap();
    assert!(matches!(err, ArchiveError::CorruptArchive { .. }), "{err}");
}

#[test]
fn aes256_roundtrip_and_tamper() {
    aes_roundtrip(EncryptionKind::Aes256);
}

#[test]
fn aes128_roundtrip_and_tamper() {
    aes_roundtrip(EncryptionKind::Aes128);
}

// ---------------------------------------------------------------------------
// Errors, probing and capabilities
// ---------------------------------------------------------------------------

#[test]
fn corrupt_archives_are_rejected() {
    let dir = tempfile::tempdir().unwrap();

    // Too small to be a ZIP archive.
    let tiny = dir.path().join("tiny.zip");
    fs::write(&tiny, b"PK\x03\x04").unwrap();
    let err = ZipFormat.open(&tiny, &open_ctx(None)).err().unwrap();
    assert!(matches!(err, ArchiveError::CorruptArchive { .. }), "{err}");

    // Stored archive with a flipped payload byte -> CRC mismatch.
    let f = dir.path().join("hello.txt");
    fs::write(&f, b"hello zip!").unwrap();
    let mut spec = CreateSpec::new(FormatId::Zip);
    spec.method = MethodChoice::Specific(Method::Store);
    let (archive, _summary) = write_zip(dir.path(), "store.zip", &spec, |w| {
        w.add(AddSource::new(&f), AddSpec::default()).unwrap();
    });
    let raw = fs::read(&archive).unwrap();
    let name_len = u16::from_le_bytes([raw[26], raw[27]]) as usize;
    let extra_len = u16::from_le_bytes([raw[28], raw[29]]) as usize;
    let data_off = 30 + name_len + extra_len;
    assert_eq!(&raw[data_off..data_off + 10], b"hello zip!");
    let mut bad = raw.clone();
    bad[data_off] ^= 0x01;
    let bad_path = dir.path().join("badcrc.zip");
    fs::write(&bad_path, &bad).unwrap();
    let mut r = open_zip(&bad_path, None);
    let err = r.open_entry(EntryId(0)).err().unwrap();
    assert!(matches!(err, ArchiveError::CorruptArchive { .. }), "{err}");
    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!((sink.ok, sink.failed), (0, 1));

    // Truncated entry data.
    let short = dir.path().join("short.zip");
    fs::write(&short, &raw[..raw.len() - 22 - 46 - 9 - 2]).unwrap();
    let err = ZipFormat.open(&short, &open_ctx(None)).err().unwrap();
    assert!(matches!(err, ArchiveError::CorruptArchive { .. }), "{err}");

    // Corrupt EOCD signature.
    let mut no_eocd = raw.clone();
    let n = no_eocd.len();
    no_eocd[n - 22] ^= 0xFF;
    let no_eocd_path = dir.path().join("noeocd.zip");
    fs::write(&no_eocd_path, &no_eocd).unwrap();
    let err = ZipFormat
        .open(&no_eocd_path, &open_ctx(None))
        .err()
        .unwrap();
    assert!(matches!(err, ArchiveError::CorruptArchive { .. }), "{err}");

    // Bad local header signature.
    let mut bad_local = raw.clone();
    bad_local[0] ^= 0xFF;
    let bad_local_path = dir.path().join("badlocal.zip");
    fs::write(&bad_local_path, &bad_local).unwrap();
    let mut r = open_zip(&bad_local_path, None);
    let err = r.open_entry(EntryId(0)).err().unwrap();
    assert!(matches!(err, ArchiveError::CorruptArchive { .. }), "{err}");
}

#[test]
fn probe_and_capabilities() {
    let f = ZipFormat;
    assert_eq!(f.id(), FormatId::Zip);
    assert_eq!(
        f.probe(Path::new("x.bin"), b"PK\x03\x04rest"),
        Some(ProbeScore::STRONG)
    );
    assert_eq!(
        f.probe(Path::new("empty.zip"), b"PK\x05\x06"),
        Some(ProbeScore::STRONG)
    );
    assert_eq!(
        f.probe(Path::new("x.zip"), b"not a zip"),
        Some(ProbeScore::WEAK)
    );
    assert_eq!(
        f.probe(Path::new("x.ZIPX"), b"not a zip"),
        Some(ProbeScore::WEAK)
    );
    assert_eq!(f.probe(Path::new("x.tar"), b"not a zip"), None);
    let caps = f.capabilities();
    assert!(caps.can_read);
    assert!(caps.can_write);
    assert!(caps.supports_aes256_write);
    assert!(caps.supports_fast_random_access);
    assert_eq!(
        caps.read_methods,
        &[Method::Store, Method::Deflate, Method::Bzip2, Method::Zstd][..]
    );
    assert_eq!(caps.write_methods, &[Method::Store, Method::Deflate][..]);
}

#[test]
fn unsupported_creation_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let tmp = dir.path().join("x.zip.tmp");
    let ctx = create_ctx(&tmp);

    for method in [Method::Bzip2, Method::Zstd, Method::Lzma] {
        let mut spec = CreateSpec::new(FormatId::Zip);
        spec.method = MethodChoice::Specific(method);
        let err = ZipFormat.create(&tmp, &spec, &ctx).err().unwrap();
        assert!(
            matches!(err, ArchiveError::UnsupportedFeature(_)),
            "{method:?}: {err}"
        );
    }
    let mut spec = CreateSpec::new(FormatId::Zip);
    spec.encrypt = Some(EncryptionSpec {
        kind: EncryptionKind::Unknown,
        password: SecretBytes::from_password("x"),
    });
    let err = ZipFormat.create(&tmp, &spec, &ctx).err().unwrap();
    assert!(matches!(err, ArchiveError::UnsupportedFeature(_)), "{err}");

    // Per-entry unsupported method; abort removes the temp file.
    let spec = CreateSpec::new(FormatId::Zip);
    let mut w = ZipFormat.create(&tmp, &spec, &ctx).unwrap();
    let file = dir.path().join("f.txt");
    fs::write(&file, b"x").unwrap();
    let err = w
        .add(
            AddSource::new(&file),
            AddSpec {
                method: Some(Method::Zstd),
                ..Default::default()
            },
        )
        .err()
        .unwrap();
    assert!(matches!(err, ArchiveError::UnsupportedFeature(_)), "{err}");
    let err = w
        .add(
            AddSource::new(&file),
            AddSpec {
                method: Some(Method::Deflate64),
                ..Default::default()
            },
        )
        .err()
        .unwrap();
    assert!(matches!(err, ArchiveError::UnsupportedFeature(_)), "{err}");
    assert!(tmp.exists());
    w.abort();
    assert!(!tmp.exists());
}

#[test]
fn missing_source_fails_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let tmp = dir.path().join("x.zip.tmp");
    let ctx = create_ctx(&tmp);
    let spec = CreateSpec::new(FormatId::Zip);
    let mut w = ZipFormat.create(&tmp, &spec, &ctx).unwrap();
    let err = w
        .add(
            AddSource::new(dir.path().join("nope.txt")),
            AddSpec::default(),
        )
        .err()
        .unwrap();
    assert!(matches!(err, ArchiveError::Io(_)), "{err}");
    w.abort();
    assert!(!tmp.exists());
}

#[cfg(unix)]
#[test]
fn symlink_roundtrip() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("real.txt"), b"real content").unwrap();
    symlink("real.txt", src.join("link.txt")).unwrap();

    let spec = CreateSpec::new(FormatId::Zip);
    let (archive, _summary) = write_zip(dir.path(), "links.zip", &spec, |w| {
        w.add(
            AddSource::with_arcname(src.join("real.txt"), ArchPath::from_utf8("real.txt")),
            AddSpec::default(),
        )
        .unwrap();
        w.add(
            AddSource::with_arcname(src.join("link.txt"), ArchPath::from_utf8("link.txt")),
            AddSpec::default(),
        )
        .unwrap();
    });
    let mut r = open_zip(&archive, None);
    let m = r.entry(EntryId(1)).unwrap();
    match &m.kind {
        EntryKind::Symlink { target } => assert_eq!(target.display, "real.txt"),
        other => panic!("expected symlink, got {other:?}"),
    }
    assert_eq!(m.size, Some(0));
    assert_eq!(read_all(&mut r, EntryId(1)), b"");
    assert_eq!(read_all(&mut r, EntryId(0)), b"real content");
    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!((sink.ok, sink.failed), (2, 0));
}

#[cfg(unix)]
#[test]
fn unix_permissions_roundtrip() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("script.sh");
    fs::write(&f, b"#!/bin/sh\necho hi\n").unwrap();
    fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
    let spec = CreateSpec::new(FormatId::Zip);
    let (archive, _summary) = write_zip(dir.path(), "perms.zip", &spec, |w| {
        w.add(AddSource::new(&f), AddSpec::default()).unwrap();
    });
    let mut r = open_zip(&archive, None);
    let m = r.entry(EntryId(0)).unwrap();
    assert_eq!(m.attributes.unix_mode, Some(0o755));
    assert_eq!(read_all(&mut r, EntryId(0)), b"#!/bin/sh\necho hi\n");
}
