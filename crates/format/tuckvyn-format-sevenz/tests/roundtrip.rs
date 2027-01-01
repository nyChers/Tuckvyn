use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tuckvyn_codec::{
    AesOps, ChecksumOps, CodecCaps, CodecMode, CodecProvider, CreateCtx, FormatFactory, OpenCtx,
    ParallelOps, ProviderId, ZipCryptoOps, unsupported_ops,
};
use tuckvyn_core::{
    AddSource, AddSpec, ArchPath, ArchiveError, ArchiveReader, CountingTestSink, CreateSpec,
    EncryptionKind, EncryptionSpec, EntryKind, EntryMeta, FormatId, Method, MethodChoice, Probe,
    SecretBytes, WriteSummary,
};
use tuckvyn_format_sevenz::SevenZFormat;

/// The 7z crate never touches the injected codec provider (sevenz-rust2
/// carries its own codecs), so a minimal provider is enough for the contexts.
struct DummyProvider;

impl CodecProvider for DummyProvider {
    fn id(&self) -> ProviderId {
        ProviderId::Rust
    }
    fn mode(&self) -> CodecMode {
        CodecMode::PureRust
    }
    fn caps(&self) -> CodecCaps {
        CodecCaps::none(CodecMode::PureRust)
    }
    fn aes(&self) -> &dyn AesOps {
        unsupported_ops()
    }
    fn zipcrypto(&self) -> &dyn ZipCryptoOps {
        unsupported_ops()
    }
    fn checksum(&self) -> &dyn ChecksumOps {
        unsupported_ops()
    }
    fn parallel(&self) -> &dyn ParallelOps {
        unsupported_ops()
    }
}

fn provider() -> Arc<dyn CodecProvider> {
    Arc::new(DummyProvider)
}

fn open_ctx(password: Option<&str>) -> OpenCtx {
    OpenCtx {
        password: password.map(SecretBytes::from_password),
        read_only: true,
        codec: provider(),
        decode_hint: None,
    }
}

/// (source file name suffix, archive name, payload; `None` = directory)
type Item<'a> = (&'a str, &'a str, Option<&'a [u8]>);

fn build(
    dir: &Path,
    archive_name: &str,
    spec: CreateSpec,
    items: &[Item<'_>],
) -> (PathBuf, WriteSummary) {
    let src_dir = dir.join("src");
    fs::create_dir_all(&src_dir).unwrap();
    let temp = dir.join(format!("{archive_name}.tmp"));
    let final_path = dir.join(archive_name);
    let ctx = CreateCtx {
        temp_path: temp.clone(),
        codec: provider(),
    };
    let factory = SevenZFormat;
    assert_eq!(factory.id(), FormatId::SevenZ);
    let mut w = factory.create(&final_path, &spec, &ctx).unwrap();
    for (i, (src_name, arc, data)) in items.iter().enumerate() {
        let src = src_dir.join(format!("{i}-{src_name}"));
        match data {
            Some(bytes) => fs::write(&src, bytes).unwrap(),
            None => fs::create_dir_all(&src).unwrap(),
        }
        w.add(
            AddSource {
                path: src,
                arcname: Some(ArchPath::from_utf8(*arc)),
            },
            AddSpec::default(),
        )
        .unwrap();
    }
    let summary = w.finish().unwrap();
    assert!(temp.exists());
    fs::rename(&temp, &final_path).unwrap();
    (final_path, summary)
}

fn read_entry(r: &mut Box<dyn ArchiveReader>, id: tuckvyn_core::EntryId) -> Vec<u8> {
    let mut s = r.open_entry(id).unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).unwrap();
    out
}

fn find(metas: &[EntryMeta], name: &str) -> EntryMeta {
    metas
        .iter()
        .find(|m| m.path.display == name)
        .unwrap_or_else(|| panic!("entry {name} not found"))
        .clone()
}

fn inner_archive_error(e: &std::io::Error) -> Option<&ArchiveError> {
    e.get_ref()
        .and_then(|inner| inner.downcast_ref::<ArchiveError>())
}

/// Stable error code of an `ArchiveError` or of one wrapped in an io::Error.
fn archive_code(e: &ArchiveError) -> &'static str {
    e.code().as_str()
}

fn io_code(e: &std::io::Error) -> String {
    match inner_archive_error(e) {
        Some(inner) => archive_code(inner).to_string(),
        None => format!("io:{:?}", e.kind()),
    }
}

const BIN: &[u8] = &[0u8, 1, 2, 3, 255, 254, 0, 7, 7, 7];

fn roundtrip_with(spec: CreateSpec, expect_crc: bool) {
    let dir = tempfile::tempdir().unwrap();
    let data = b"hello 7z world, hello 7z world! ".repeat(400);
    let items: &[Item<'_>] = &[
        ("a", "hello.txt", Some(data.as_slice())),
        ("d", "dir", None),
        ("b", "dir/inner.bin", Some(BIN)),
    ];
    let (path, summary) = build(dir.path(), "a.7z", spec, items);
    assert_eq!(summary.entries, 3);
    assert_eq!(summary.bytes_in, (data.len() + BIN.len()) as u64);
    assert_eq!(summary.bytes_out, fs::metadata(&path).unwrap().len());

    let mut r = SevenZFormat.open(&path, &open_ctx(None)).unwrap();
    assert_eq!(r.len(), 3);
    let metas: Vec<EntryMeta> = r.iter_entries().map(|m| m.unwrap()).collect();
    let hello = find(&metas, "hello.txt");
    assert!(matches!(hello.kind, EntryKind::File));
    assert_eq!(hello.size, Some(data.len() as u64));
    let dir_meta = find(&metas, "dir");
    assert!(matches!(dir_meta.kind, EntryKind::Dir));
    let inner = find(&metas, "dir/inner.bin");
    assert!(matches!(inner.kind, EntryKind::File));
    if expect_crc {
        assert!(hello.crc32.is_some());
    }
    assert_eq!(read_entry(&mut r, hello.id), data);
    assert_eq!(read_entry(&mut r, inner.id), BIN);
    assert_eq!(r.entry(hello.id).unwrap().path.display, "hello.txt");
    assert!(r.open_entry(dir_meta.id).is_err());

    // Concurrent, owned stream is Send.
    let mut stream = r.open_entry_stream(hello.id, None).unwrap();
    fn assert_send<T: Send>(_: &T) {}
    assert_send(&stream);
    let mut out = Vec::new();
    stream.read_to_end(&mut out).unwrap();
    assert_eq!(out, data);

    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!(sink.failed, 0, "failures: {:?}", sink.failures);
    assert_eq!(sink.ok, 3);
    assert_eq!(sink.bytes, (data.len() + BIN.len()) as u64);
}

#[test]
fn lzma2_roundtrip_non_solid() {
    roundtrip_with(CreateSpec::new(FormatId::SevenZ), false);
}

#[test]
fn lzma2_roundtrip_solid() {
    let mut spec = CreateSpec::new(FormatId::SevenZ);
    spec.solid = true;
    roundtrip_with(spec, false);
}

#[test]
fn store_roundtrip() {
    let mut spec = CreateSpec::new(FormatId::SevenZ);
    spec.method = MethodChoice::Specific(Method::Store);
    roundtrip_with(spec, true);
}

#[test]
fn aes256_roundtrip_and_password_errors() {
    let dir = tempfile::tempdir().unwrap();
    let data = b"top secret payload top secret payload. ".repeat(300);
    let mut spec = CreateSpec::new(FormatId::SevenZ);
    spec.encrypt = Some(EncryptionSpec {
        kind: EncryptionKind::Aes256,
        password: SecretBytes::from_password("s3cret-pass"),
    });
    let (path, _) = build(
        dir.path(),
        "enc.7z",
        spec,
        &[("a", "secret.txt", Some(data.as_slice()))],
    );

    // Header is plaintext: the entry list is visible without a password and
    // the entry is flagged as encrypted.
    let mut r = SevenZFormat.open(&path, &open_ctx(None)).unwrap();
    let meta = r.iter_entries().next().unwrap().unwrap();
    assert_eq!(meta.encrypted, Some(EncryptionKind::Aes256));
    let no_pw = (|| -> Result<(), String> {
        let mut s = r
            .open_entry(meta.id)
            .map_err(|e| archive_code(&e).to_string())?;
        let mut out = Vec::new();
        s.read_to_end(&mut out).map_err(|e| io_code(&e))?;
        Ok(())
    })();
    assert!(
        no_pw.as_ref().err().map(|s| s.as_str()) == Some("E_PASSWORD_REQUIRED"),
        "no-password result: {no_pw:?}"
    );

    // Wrong password: either open() rejects the header or the stream fails
    // with WrongPassword.
    let wrong: Result<(), String> = match SevenZFormat.open(&path, &open_ctx(Some("wrong-pass"))) {
        Ok(mut r) => {
            let mut s = r.open_entry(meta.id).unwrap();
            let mut out = Vec::new();
            s.read_to_end(&mut out).map(|_| ()).map_err(|e| io_code(&e))
        }
        Err(e) => Err(archive_code(&e).to_string()),
    };
    assert!(
        wrong.as_ref().err().map(|s| s.as_str()) == Some("E_WRONG_PASSWORD"),
        "wrong-password result: {wrong:?}"
    );

    // Correct password.
    let mut r = SevenZFormat
        .open(&path, &open_ctx(Some("s3cret-pass")))
        .unwrap();
    {
        let mut s = r.open_entry(meta.id).unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).unwrap();
        assert_eq!(out, data);
    }
    let mut sink = CountingTestSink::default();
    r.test(&mut sink).unwrap();
    assert_eq!(sink.failed, 0, "failures: {:?}", sink.failures);
    assert_eq!(sink.ok, 1);
}

#[test]
fn aes256_store_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let data = b"stored-and-encrypted".repeat(100);
    let mut spec = CreateSpec::new(FormatId::SevenZ);
    spec.method = MethodChoice::Specific(Method::Store);
    spec.solid = true;
    spec.encrypt = Some(EncryptionSpec {
        kind: EncryptionKind::Aes256,
        password: SecretBytes::from_password("pw"),
    });
    let (path, _) = build(
        dir.path(),
        "encstore.7z",
        spec,
        &[("a", "one.bin", Some(data.as_slice()))],
    );
    let mut r = SevenZFormat.open(&path, &open_ctx(Some("pw"))).unwrap();
    let meta = r.iter_entries().next().unwrap().unwrap();
    assert_eq!(read_entry(&mut r, meta.id), data);
}

#[test]
fn corrupt_payload_is_detected() {
    let dir = tempfile::tempdir().unwrap();
    let data = b"payload that will be corrupted".repeat(50);
    let mut spec = CreateSpec::new(FormatId::SevenZ);
    spec.method = MethodChoice::Specific(Method::Store);
    let (path, _) = build(
        dir.path(),
        "bad.7z",
        spec,
        &[("a", "bad.txt", Some(data.as_slice()))],
    );
    let mut bytes = fs::read(&path).unwrap();
    let idx = 40.min(bytes.len() - 1);
    bytes[idx] ^= 0x55;
    let bad = dir.path().join("bad2.7z");
    fs::write(&bad, &bytes).unwrap();

    let result = (|| -> Result<(), String> {
        let mut r = SevenZFormat
            .open(&bad, &open_ctx(None))
            .map_err(|e| archive_code(&e).to_string())?;
        let meta = r
            .iter_entries()
            .next()
            .unwrap()
            .map_err(|e| archive_code(&e).to_string())?;
        let mut s = r
            .open_entry(meta.id)
            .map_err(|e| archive_code(&e).to_string())?;
        let mut out = Vec::new();
        s.read_to_end(&mut out).map_err(|e| io_code(&e))?;
        Ok(())
    })();
    assert!(
        result.as_ref().err().map(|s| s.as_str()) == Some("E_CORRUPT_ARCHIVE"),
        "corrupt result: {result:?}"
    );
}

#[test]
fn abort_removes_partial_file() {
    let dir = tempfile::tempdir().unwrap();
    let temp = dir.path().join("abort.tmp");
    let ctx = CreateCtx {
        temp_path: temp.clone(),
        codec: provider(),
    };
    let w = SevenZFormat
        .create(
            &dir.path().join("abort.7z"),
            &CreateSpec::new(FormatId::SevenZ),
            &ctx,
        )
        .unwrap();
    assert!(temp.exists());
    w.abort();
    assert!(!temp.exists());
}

#[test]
fn probe_and_unsupported_requests() {
    let factory = SevenZFormat;
    assert_eq!(
        factory.probe(
            Path::new("x.bin"),
            &[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C, 0, 4]
        ),
        Some(Probe::STRONG)
    );
    assert_eq!(
        factory.probe(Path::new("x.7z"), b"not a 7z"),
        Some(Probe::WEAK)
    );
    assert_eq!(factory.probe(Path::new("x.zip"), b"PK\x03\x04"), None);

    let caps = factory.capabilities();
    assert!(caps.can_read && caps.can_write);
    assert!(caps.supports_aes256_write);
    assert!(!caps.supports_multi_volume_write);

    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src.txt");
    fs::write(&src, b"x").unwrap();
    let temp = dir.path().join("u.tmp");
    let ctx = CreateCtx {
        temp_path: temp.clone(),
        codec: provider(),
    };

    let mut spec = CreateSpec::new(FormatId::SevenZ);
    spec.method = MethodChoice::Specific(Method::Bzip2);
    let err = factory
        .create(&dir.path().join("u.7z"), &spec, &ctx)
        .err()
        .unwrap();
    assert!(
        matches!(err, ArchiveError::UnsupportedFeature(_)),
        "{err:?}"
    );

    let spec = CreateSpec::new(FormatId::SevenZ);
    let mut w = factory
        .create(&dir.path().join("u2.7z"), &spec, &ctx)
        .unwrap();
    let err = w
        .add(
            AddSource {
                path: src.clone(),
                arcname: None,
            },
            AddSpec {
                method: Some(Method::Store),
                ..AddSpec::default()
            },
        )
        .err()
        .unwrap();
    assert!(
        matches!(err, ArchiveError::UnsupportedFeature(_)),
        "{err:?}"
    );
    w.abort();

    // Per-entry encryption on an unencrypted archive is refused.
    let mut w = factory
        .create(&dir.path().join("u3.7z"), &spec, &ctx)
        .unwrap();
    let err = w
        .add(
            AddSource {
                path: src,
                arcname: None,
            },
            AddSpec {
                encryption: Some(EncryptionSpec {
                    kind: EncryptionKind::Aes256,
                    password: SecretBytes::from_password("pw"),
                }),
                ..AddSpec::default()
            },
        )
        .err()
        .unwrap();
    assert!(
        matches!(err, ArchiveError::UnsupportedFeature(_)),
        "{err:?}"
    );
    w.abort();
}
