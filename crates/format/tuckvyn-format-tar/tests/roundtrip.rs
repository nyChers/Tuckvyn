use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tuckvyn_codec::{CodecProvider, CreateCtx, Encoder, FormatFactory, OpenCtx, XzOpts};
use tuckvyn_core::{
    AddSource, AddSpec, ArchPath, ArchiveError, ArchiveWriter, CompressionLevel, CountingTestSink,
    CreateSpec, EncryptionKind, EncryptionSpec, EntryId, EntryKind, FormatId, Method, MethodChoice,
    SecretBytes, TimeStamp,
};
use tuckvyn_format_tar::{TarBz2Format, TarFormat, TarGzFormat, TarXzFormat, TarZstFormat};

fn codec() -> Arc<dyn CodecProvider> {
    std::sync::Arc::new(tuckvyn_codec_hp::HpCodec)
}

fn open_ctx() -> OpenCtx {
    OpenCtx {
        password: None,
        read_only: true,
        codec: codec(),
        decode_hint: None,
    }
}

fn create_ctx(temp: &Path) -> CreateCtx {
    CreateCtx {
        temp_path: temp.to_path_buf(),
        codec: codec(),
    }
}

fn tmp_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(name)
}

fn commit(w: Box<dyn ArchiveWriter>, tmp: &Path, archive: &Path) -> tuckvyn_core::WriteSummary {
    let summary = w.finish().unwrap();
    fs::rename(tmp, archive).unwrap();
    summary
}

fn read_all(mut r: Box<dyn tuckvyn_core::EntryStream + '_>) -> Vec<u8> {
    let mut buf = Vec::new();
    r.read_to_end(&mut buf).unwrap();
    buf
}

fn write_sources(dir: &Path) -> (PathBuf, PathBuf, PathBuf, PathBuf, PathBuf) {
    let src = dir.join("src");
    fs::create_dir_all(&src).unwrap();
    let hello = src.join("hello.txt");
    fs::write(&hello, b"hello tar\n").unwrap();
    let big = src.join("big.bin");
    let big_data: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
    fs::write(&big, &big_data).unwrap();
    let empty = src.join("empty.txt");
    fs::write(&empty, b"").unwrap();
    let sub = src.join("sub");
    fs::create_dir(&sub).unwrap();
    let nested = sub.join("nested.txt");
    fs::write(&nested, b"nested").unwrap();
    (hello, big, empty, sub, nested)
}

#[test]
fn tar_plain_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let (hello, big, empty, sub, nested) = write_sources(dir.path());
    let archive = dir.path().join("out.tar");
    let tmp = tmp_path(dir.path(), "out.tmp");
    let ctx = create_ctx(&tmp);

    let mut w = TarFormat
        .create(&archive, &CreateSpec::new(FormatId::Tar), &ctx)
        .unwrap();
    let add = |w: &mut Box<dyn ArchiveWriter>, path: &Path, name: &str| {
        w.add(
            AddSource::with_arcname(path, ArchPath::from_utf8(name)),
            AddSpec::default(),
        )
        .unwrap();
    };
    add(&mut w, &hello, "hello.txt");
    add(&mut w, &big, "big.bin");
    add(&mut w, &empty, "empty.txt");
    add(&mut w, &sub, "sub");
    add(&mut w, &nested, "sub/nested.txt");
    let summary = commit(w, &tmp, &archive);
    assert_eq!(summary.entries, 5);
    assert_eq!(summary.bytes_in, 10 + 100_000 + 6);
    assert_eq!(summary.bytes_out, fs::metadata(&archive).unwrap().len());
    assert_eq!(summary.bytes_out % 512, 0);
    assert!(summary.warnings.is_empty());

    let mut r = TarFormat.open(&archive, &open_ctx()).unwrap();
    assert_eq!(r.len(), 5);
    let metas: Vec<_> = r.iter_entries().map(|e| e.unwrap()).collect();
    let names: Vec<&str> = metas.iter().map(|m| m.path.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "hello.txt",
            "big.bin",
            "empty.txt",
            "sub/",
            "sub/nested.txt"
        ]
    );
    assert!(matches!(metas[0].kind, EntryKind::File));
    assert_eq!(metas[0].size, Some(10));
    assert_eq!(metas[0].compressed_size, None);
    assert_eq!(metas[0].crc32, None);
    assert_eq!(metas[0].method.as_deref(), Some("store"));
    assert_eq!(metas[0].attributes.unix_mode, Some(0o644));
    assert_eq!(metas[3].attributes.unix_mode, Some(0o755));
    assert!(matches!(metas[3].kind, EntryKind::Dir));
    assert!(metas[0].mtime.is_some());
    assert_eq!(metas[1].size, Some(100_000));

    assert_eq!(read_all(r.open_entry(EntryId(0)).unwrap()), b"hello tar\n");
    let big_data: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
    assert_eq!(read_all(r.open_entry(EntryId(1)).unwrap()), big_data);
    assert_eq!(read_all(r.open_entry(EntryId(2)).unwrap()), b"");
    assert_eq!(
        read_all(r.open_entry(EntryId(4)).unwrap()),
        b"nested".to_vec()
    );

    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!(sink.ok, 5);
    assert_eq!(sink.failed, 0);
    assert_eq!(sink.bytes, 10 + 100_000 + 6);
    assert!(sink.failures.is_empty());
    // Out-of-range entry id.
    assert!(r.entry(EntryId(99)).is_err());
    assert!(r.open_entry(EntryId(99)).is_err());
}

#[test]
fn empty_archive_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("empty.tar");
    let tmp = tmp_path(dir.path(), "empty.tmp");
    let ctx = create_ctx(&tmp);
    let w = TarFormat
        .create(&archive, &CreateSpec::new(FormatId::Tar), &ctx)
        .unwrap();
    let summary = commit(w, &tmp, &archive);
    assert_eq!(summary.entries, 0);
    assert_eq!(fs::metadata(&archive).unwrap().len(), 1024);

    let mut r = TarFormat.open(&archive, &open_ctx()).unwrap();
    assert_eq!(r.len(), 0);
    assert!(r.is_empty());
    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!(sink.ok, 0);
}

#[test]
fn tar_gz_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let (hello, big, _empty, _sub, _nested) = write_sources(dir.path());
    let archive = dir.path().join("out.tar.gz");
    let tmp = tmp_path(dir.path(), "out.tmp");
    let ctx = create_ctx(&tmp);

    let mut spec = CreateSpec::new(FormatId::TarGz);
    spec.level = CompressionLevel::Best;
    let mut w = TarGzFormat.create(&archive, &spec, &ctx).unwrap();
    w.add(
        AddSource::with_arcname(&hello, ArchPath::from_utf8("hello.txt")),
        AddSpec::default(),
    )
    .unwrap();
    w.add(
        AddSource::with_arcname(&big, ArchPath::from_utf8("big.bin")),
        AddSpec::default(),
    )
    .unwrap();
    let summary = commit(w, &tmp, &archive);
    assert_eq!(summary.entries, 2);
    assert_eq!(summary.bytes_in, 10 + 100_000);
    let bytes = fs::read(&archive).unwrap();
    assert_eq!(&bytes[..2], &[0x1f, 0x8b]);

    let mut r = TarGzFormat.open(&archive, &open_ctx()).unwrap();
    assert_eq!(r.len(), 2);
    let metas: Vec<_> = r.iter_entries().map(|e| e.unwrap()).collect();
    assert_eq!(metas[0].path.as_str(), "hello.txt");
    assert_eq!(metas[0].method.as_deref(), Some("deflate"));
    assert_eq!(read_all(r.open_entry(EntryId(0)).unwrap()), b"hello tar\n");
    let big_data: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
    assert_eq!(read_all(r.open_entry(EntryId(1)).unwrap()), big_data);

    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!(sink.ok, 2);
    assert_eq!(sink.failed, 0);

    // A single magic match (no extension) is still a MEDIUM probe result.
    let head = &bytes[..8];
    assert!(TarGzFormat.probe(Path::new("blob"), head).is_some());
    assert!(TarGzFormat.probe(Path::new("x.tgz"), head).is_some());
    assert!(TarGzFormat.probe(Path::new("x.bin"), &[0u8; 8]).is_none());
}

#[test]
fn tar_gz_bad_trailer_is_reported_by_test() {
    let dir = tempfile::tempdir().unwrap();
    let hello = dir.path().join("hello.txt");
    fs::write(&hello, b"payload for corruption test").unwrap();
    let archive = dir.path().join("out.tar.gz");
    let tmp = tmp_path(dir.path(), "out.tmp");
    let ctx = create_ctx(&tmp);
    let mut w = TarGzFormat
        .create(&archive, &CreateSpec::new(FormatId::TarGz), &ctx)
        .unwrap();
    w.add(AddSource::new(&hello), AddSpec::default()).unwrap();
    w.finish().unwrap();
    fs::rename(&tmp, &archive).unwrap();

    // Flip a bit in the gzip ISIZE trailer: the deflate stream still decodes
    // and the TAR blocks are intact, but the trailer no longer matches.
    let mut bytes = fs::read(&archive).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    let bad = dir.path().join("bad.tar.gz");
    fs::write(&bad, &bytes).unwrap();

    let mut r = TarGzFormat.open(&bad, &open_ctx()).unwrap();
    assert_eq!(
        read_all(r.open_entry(EntryId(0)).unwrap()),
        b"payload for corruption test"
    );
    let mut sink = CountingTestSink::default();
    let res = r.test(&mut sink);
    assert!(
        matches!(res, Err(ArchiveError::CorruptArchive { .. })),
        "unexpected result: {:?}",
        res.err()
    );
    assert_eq!(sink.ok, 1);
}

#[test]
fn long_names_and_unicode_use_pax_or_split() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("payload.txt");
    fs::write(&src, b"data").unwrap();
    let archive = dir.path().join("names.tar");

    let split_name = format!("{}/{}/{}", "a".repeat(70), "b".repeat(70), "c".repeat(20));
    let pax_name = format!("{}.txt", "p".repeat(150));
    let unicode_name = "目录/文件-é-日本語.txt";

    let tmp = tmp_path(dir.path(), "names.tmp");
    let ctx = create_ctx(&tmp);
    let mut w = TarFormat
        .create(&archive, &CreateSpec::new(FormatId::Tar), &ctx)
        .unwrap();
    for name in [&split_name, &pax_name, unicode_name] {
        w.add(
            AddSource::with_arcname(&src, ArchPath::from_utf8(name)),
            AddSpec::default(),
        )
        .unwrap();
    }
    let summary = commit(w, &tmp, &archive);
    assert_eq!(summary.entries, 3);
    // The over-long name is carried in a PAX extended header record.
    let raw = fs::read(&archive).unwrap();
    assert!(raw.windows(9).any(|w| w == b"PaxHeader"));

    let mut r = TarFormat.open(&archive, &open_ctx()).unwrap();
    let metas: Vec<_> = r.iter_entries().map(|e| e.unwrap()).collect();
    assert_eq!(
        metas.iter().map(|m| m.path.as_str()).collect::<Vec<_>>(),
        vec![split_name.as_str(), pax_name.as_str(), unicode_name]
    );
    for id in 0..3 {
        assert_eq!(read_all(r.open_entry(EntryId(id)).unwrap()), b"data");
    }
    assert!(r.test(&mut CountingTestSink::default()).is_ok());
}

#[cfg(unix)]
#[test]
fn symlinks_roundtrip() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("target.txt");
    fs::write(&target, b"target data").unwrap();
    let link = dir.path().join("link");
    symlink("target.txt", &link).unwrap();
    let archive = dir.path().join("links.tar");
    let tmp = tmp_path(dir.path(), "links.tmp");
    let ctx = create_ctx(&tmp);

    let mut w = TarFormat
        .create(&archive, &CreateSpec::new(FormatId::Tar), &ctx)
        .unwrap();
    w.add(
        AddSource::with_arcname(&target, ArchPath::from_utf8("target.txt")),
        AddSpec::default(),
    )
    .unwrap();
    w.add(
        AddSource::with_arcname(&link, ArchPath::from_utf8("link")),
        AddSpec::default(),
    )
    .unwrap();
    let summary = commit(w, &tmp, &archive);
    assert_eq!(summary.entries, 2);
    assert_eq!(summary.bytes_in, 11);

    let mut r = TarFormat.open(&archive, &open_ctx()).unwrap();
    let link_meta = r.entry(EntryId(1)).unwrap();
    match &link_meta.kind {
        EntryKind::Symlink { target } => assert_eq!(target.as_str(), "target.txt"),
        other => panic!("unexpected kind: {other:?}"),
    }
    assert_eq!(link_meta.size, Some(0));
    assert_eq!(read_all(r.open_entry(EntryId(1)).unwrap()), b"");
    assert_eq!(read_all(r.open_entry(EntryId(0)).unwrap()), b"target data");
    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!(sink.ok, 2);
    assert_eq!(sink.bytes, 11);
}

// ---------------------------------------------------------------------------
// Hand-crafted archives (GNU long names, ustar prefix, PAX records)
// ---------------------------------------------------------------------------

fn put_octal_field(b: &mut [u8; 512], start: usize, len: usize, value: u64) {
    let digits = len - 1;
    let s = format!("{:0width$o}", value, width = digits);
    b[start..start + digits].copy_from_slice(s.as_bytes());
    b[start + digits] = 0;
}

fn raw_header(name: &str, size: u64, typeflag: u8, link: &str, prefix: Option<&str>) -> [u8; 512] {
    let mut b = [0u8; 512];
    let nb = name.as_bytes();
    let n = nb.len().min(100);
    b[..n].copy_from_slice(&nb[..n]);
    put_octal_field(&mut b, 100, 8, 0o644);
    put_octal_field(&mut b, 108, 8, 0);
    put_octal_field(&mut b, 116, 8, 0);
    put_octal_field(&mut b, 124, 12, size);
    put_octal_field(&mut b, 136, 12, 1_700_000_000);
    for x in &mut b[148..156] {
        *x = b' ';
    }
    b[156] = typeflag;
    let lb = link.as_bytes();
    let l = lb.len().min(100);
    b[157..157 + l].copy_from_slice(&lb[..l]);
    b[257..263].copy_from_slice(b"ustar\0");
    b[263..265].copy_from_slice(b"00");
    if let Some(p) = prefix {
        let pb = p.as_bytes();
        let pn = pb.len().min(155);
        b[345..345 + pn].copy_from_slice(&pb[..pn]);
    }
    let sum: u64 = b.iter().map(|&x| x as u64).sum();
    let chk = format!("{:06o}\0 ", sum);
    b[148..156].copy_from_slice(chk.as_bytes());
    b
}

fn append_padded(out: &mut Vec<u8>, data: &[u8]) {
    out.extend_from_slice(data);
    let pad = (512 - data.len() % 512) % 512;
    out.extend(std::iter::repeat_n(0u8, pad));
}

fn pax_record(key: &str, value: &str) -> Vec<u8> {
    let base = key.len() + value.len() + 3;
    let mut len = base + 1;
    loop {
        let digits = len.to_string().len();
        let total = base + digits;
        if total == len {
            break;
        }
        len = total;
    }
    format!("{len} {key}={value}\n").into_bytes()
}

#[test]
fn reads_gnu_longname_prefix_and_pax() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("crafted.tar");
    let long = format!("{}/long-name.txt", "gnu/".repeat(30));
    let mut tar = Vec::new();

    // 1. GNU LongLink record followed by a regular entry.
    tar.extend_from_slice(&raw_header(
        "././@LongLink",
        (long.len() + 1) as u64,
        b'L',
        "",
        None,
    ));
    append_padded(&mut tar, format!("{long}\0").as_bytes());
    tar.extend_from_slice(&raw_header(&long[..100], 5, b'0', "", None));
    append_padded(&mut tar, b"hello");

    // 2. ustar prefix/name split.
    tar.extend_from_slice(&raw_header("file.txt", 2, b'0', "", Some("pre/fix")));
    append_padded(&mut tar, b"hi");

    // 3. PAX header overriding path, size and mtime for the next entry.
    let mut pax = Vec::new();
    pax.extend_from_slice(&pax_record("path", "pax/overridden/name.txt"));
    pax.extend_from_slice(&pax_record("size", "3"));
    pax.extend_from_slice(&pax_record("mtime", "1700000000.5"));
    tar.extend_from_slice(&raw_header(
        "PaxHeaders/x",
        pax.len() as u64,
        b'x',
        "",
        None,
    ));
    append_padded(&mut tar, &pax);
    tar.extend_from_slice(&raw_header("dummy", 0, b'0', "", None));
    append_padded(&mut tar, b"abc");

    // 4. PAX global mtime applied to a normal entry, then GNU long link target.
    let mut gpax = Vec::new();
    gpax.extend_from_slice(&pax_record("mtime", "-0.5"));
    tar.extend_from_slice(&raw_header(
        "pax_global_header",
        gpax.len() as u64,
        b'g',
        "",
        None,
    ));
    append_padded(&mut tar, &gpax);
    tar.extend_from_slice(&raw_header("withlink", 0, b'2', "short-target", None));

    let long_target = format!("{}/target.txt", "tgt/".repeat(30));
    tar.extend_from_slice(&raw_header(
        "././@LongLink",
        (long_target.len() + 1) as u64,
        b'K',
        "",
        None,
    ));
    append_padded(&mut tar, format!("{long_target}\0").as_bytes());
    tar.extend_from_slice(&raw_header("somelink", 0, b'2', "truncated-target", None));
    tar.extend_from_slice(&[0u8; 1024]);
    fs::write(&archive, &tar).unwrap();

    let mut r = TarFormat.open(&archive, &open_ctx()).unwrap();
    assert_eq!(r.len(), 5);
    let metas: Vec<_> = r.iter_entries().map(|e| e.unwrap()).collect();
    assert_eq!(metas[0].path.as_str(), long);
    assert_eq!(metas[0].size, Some(5));
    assert_eq!(metas[1].path.as_str(), "pre/fix/file.txt");
    assert_eq!(metas[1].size, Some(2));
    assert_eq!(metas[2].path.as_str(), "pax/overridden/name.txt");
    assert_eq!(metas[2].size, Some(3));
    assert_eq!(
        metas[2].mtime,
        Some(TimeStamp::new(1_700_000_000, 500_000_000))
    );
    assert_eq!(metas[3].path.as_str(), "withlink");
    assert_eq!(metas[3].mtime, Some(TimeStamp::new(-1, 500_000_000)));
    match &metas[3].kind {
        EntryKind::Symlink { target } => assert_eq!(target.as_str(), "short-target"),
        other => panic!("unexpected kind: {other:?}"),
    }
    assert_eq!(metas[4].path.as_str(), "somelink");
    match &metas[4].kind {
        EntryKind::Symlink { target } => assert_eq!(target.as_str(), long_target),
        other => panic!("unexpected kind: {other:?}"),
    }

    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!(sink.ok, 5);
    assert_eq!(sink.bytes, 5 + 2 + 3);
}

#[test]
fn truncated_plain_tar_metadata_is_corrupt() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("cut.tar");
    let full = {
        let mut tar = Vec::new();
        tar.extend_from_slice(&raw_header("a.txt", 100, b'0', "", None));
        append_padded(&mut tar, &[b'x'; 100]);
        tar.extend_from_slice(&[0u8; 1024]);
        tar
    };
    // Cut inside the payload's padding: the header is valid but data is short.
    fs::write(&archive, &full[..512 + 50]).unwrap();
    let mut r = TarFormat.open(&archive, &open_ctx()).unwrap();
    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!(sink.failed, 1);
    assert_eq!(sink.ok, 0);

    // Cut inside a header: open fails as corrupt archive.
    fs::write(&archive, &full[..300]).unwrap();
    let err = TarFormat.open(&archive, &open_ctx()).err().unwrap();
    assert!(
        matches!(err, ArchiveError::CorruptArchive { .. }),
        "{err:?}"
    );

    // A bad header checksum is corrupt as well.
    let mut bad = full.clone();
    bad[0] ^= 0xff;
    fs::write(&archive, &bad).unwrap();
    let err = TarFormat.open(&archive, &open_ctx()).err().unwrap();
    assert!(
        matches!(err, ArchiveError::CorruptArchive { .. }),
        "{err:?}"
    );
}

// ---------------------------------------------------------------------------
// tar.bz2 / tar.xz / tar.zst read-only formats
// ---------------------------------------------------------------------------

fn compress_with(codec: &Arc<dyn CodecProvider>, kind: &str, data: &[u8]) -> Vec<u8> {
    let mut enc: Box<dyn Encoder> = match kind {
        "bz2" => codec.bzip2_encoder(9).unwrap(),
        "xz" => codec.xz_encoder(XzOpts { preset: 1 }).unwrap(),
        "zst" => codec.zstd_encoder(3).unwrap(),
        _ => panic!("unknown kind {kind}"),
    };
    enc.write_all(data).unwrap();
    enc.finish().unwrap();
    let mut out = Vec::new();
    enc.read_to_end(&mut out).unwrap();
    out
}

#[test]
fn reads_compressed_tars() {
    let dir = tempfile::tempdir().unwrap();
    let hello = dir.path().join("hello.txt");
    fs::write(&hello, b"compressed tar payload").unwrap();
    let plain = dir.path().join("plain.tar");

    // Build a plain tar that we then compress by hand.
    let tmp = tmp_path(dir.path(), "plain.tmp");
    let ctx = create_ctx(&tmp);
    let mut w = TarFormat
        .create(&plain, &CreateSpec::new(FormatId::Tar), &ctx)
        .unwrap();
    w.add(
        AddSource::with_arcname(&hello, ArchPath::from_utf8("hello.txt")),
        AddSpec::default(),
    )
    .unwrap();
    w.add(
        AddSource::with_arcname(&hello, ArchPath::from_utf8("again/data.txt")),
        AddSpec::default(),
    )
    .unwrap();
    commit(w, &tmp, &plain);
    let tar_bytes = fs::read(&plain).unwrap();

    let provider = codec();
    for (kind, filename) in [
        ("bz2", "out.tar.bz2"),
        ("xz", "out.tar.xz"),
        ("zst", "out.tar.zst"),
    ] {
        let compressed = compress_with(&provider, kind, &tar_bytes);
        let path = dir.path().join(filename);
        fs::write(&path, &compressed).unwrap();

        let factory: &dyn FormatFactory = match kind {
            "bz2" => &TarBz2Format,
            "xz" => &TarXzFormat,
            _ => &TarZstFormat,
        };
        assert!(factory.capabilities().can_read);
        assert!(!factory.capabilities().can_write);
        let head = &compressed[..compressed.len().min(8)];
        assert!(
            factory.probe(&path, head).is_some(),
            "probe failed for {kind}"
        );
        // Magic without a known extension is still recognized.
        assert!(factory.probe(Path::new("blob"), head).is_some());
        // Non-matching data with the extension is only a weak hint.
        let weak = factory.probe(&path, &[0u8; 8]);
        assert!(weak.is_some());

        let spec = CreateSpec::new(factory.id());
        let err = factory
            .create(&dir.path().join("nope"), &spec, &ctx)
            .err()
            .unwrap();
        assert!(
            matches!(err, ArchiveError::UnsupportedFeature(_)),
            "create should be unsupported for {kind}: {err:?}"
        );

        let mut r = factory.open(&path, &open_ctx()).unwrap();
        assert_eq!(r.len(), 2, "{kind}");
        let metas: Vec<_> = r.iter_entries().map(|e| e.unwrap()).collect();
        assert_eq!(metas[0].path.as_str(), "hello.txt");
        assert_eq!(metas[1].path.as_str(), "again/data.txt");
        assert_eq!(
            metas[0].method.as_deref(),
            Some(match kind {
                "bz2" => "bzip2",
                "xz" => "xz",
                _ => "zstd",
            })
        );
        assert_eq!(
            read_all(r.open_entry(EntryId(0)).unwrap()),
            b"compressed tar payload"
        );
        assert_eq!(
            read_all(r.open_entry(EntryId(1)).unwrap()),
            b"compressed tar payload"
        );
        let mut sink = CountingTestSink::default();
        r.test(&mut sink).unwrap();
        assert_eq!(sink.ok, 2, "{kind}");
        assert_eq!(sink.failed, 0, "{kind}");
    }

    // Corrupt compressed data fails cleanly (corrupt archive, not a panic).
    let bad_path = dir.path().join("bad.tar.xz");
    let mut bad = fs::read(dir.path().join("out.tar.xz")).unwrap();
    let mid = bad.len() / 2;
    bad[mid] ^= 0x55;
    fs::write(&bad_path, &bad).unwrap();
    let res = match TarXzFormat.open(&bad_path, &open_ctx()) {
        Ok(mut r) => r.test(&mut CountingTestSink::default()),
        Err(e) => Err(e),
    };
    assert!(
        matches!(
            res,
            Err(ArchiveError::CorruptArchive { .. }) | Err(ArchiveError::Io(_))
        ),
        "unexpected result: {res:?}"
    );
}

#[test]
fn unsupported_create_options() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("never.tar");
    let tmp = tmp_path(dir.path(), "never.tmp");
    let ctx = create_ctx(&tmp);

    // Encryption is not supported for TAR.
    let mut spec = CreateSpec::new(FormatId::Tar);
    spec.encrypt = Some(EncryptionSpec {
        kind: EncryptionKind::Aes256,
        password: SecretBytes::from_password("pw"),
    });
    let err = TarFormat.create(&archive, &spec, &ctx).err().unwrap();
    assert!(
        matches!(err, ArchiveError::UnsupportedFeature(_)),
        "{err:?}"
    );

    // Compression in plain TAR is not supported.
    let mut spec = CreateSpec::new(FormatId::Tar);
    spec.method = MethodChoice::Specific(Method::Deflate);
    let err = TarFormat.create(&archive, &spec, &ctx).err().unwrap();
    assert!(
        matches!(err, ArchiveError::UnsupportedFeature(_)),
        "{err:?}"
    );

    // Per-entry method that is not available for the archive kind.
    let src = dir.path().join("f.txt");
    fs::write(&src, b"x").unwrap();
    let mut w = TarFormat
        .create(&archive, &CreateSpec::new(FormatId::Tar), &ctx)
        .unwrap();
    let spec = AddSpec {
        method: Some(Method::Deflate),
        ..AddSpec::default()
    };
    let err = w.add(AddSource::new(&src), spec).err().unwrap();
    assert!(
        matches!(err, ArchiveError::UnsupportedFeature(_)),
        "{err:?}"
    );
    // Explicit method Store is accepted.
    w.add(
        AddSource::new(&src),
        AddSpec {
            method: Some(Method::Store),
            mtime: Some(TimeStamp::new(1_700_000_000, 123_000_000)),
            unix_mode: Some(0o600),
            ..AddSpec::default()
        },
    )
    .unwrap();
    w.finish().unwrap();
    fs::rename(&tmp, &archive).unwrap();
    let mut r = TarFormat.open(&archive, &open_ctx()).unwrap();
    let m = r.entry(EntryId(0)).unwrap();
    assert_eq!(m.path.as_str(), "f.txt");
    assert_eq!(m.attributes.unix_mode, Some(0o600));
    assert_eq!(m.mtime, Some(TimeStamp::new(1_700_000_000, 123_000_000)));
    assert_eq!(read_all(r.open_entry(EntryId(0)).unwrap()), b"x");

    // Abort removes the temporary file.
    let aborted_tmp = tmp_path(dir.path(), "aborted.tmp");
    let ctx2 = create_ctx(&aborted_tmp);
    let w = TarFormat
        .create(&archive, &CreateSpec::new(FormatId::Tar), &ctx2)
        .unwrap();
    w.abort();
    assert!(!aborted_tmp.exists());
}
