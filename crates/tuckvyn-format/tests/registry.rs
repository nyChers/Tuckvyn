//! Integration tests for the format registry: probing, open/create routing,
//! capability reporting and read-only format handling.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tuckvyn_codec::{CodecEncoder, CreateCtx, OpenCtx, XzOpts};
use tuckvyn_codec_hp::HpCodec;
use tuckvyn_core::{
    AddSource, AddSpec, ArchiveError, CreateSpec, EncryptionKind, EncryptionSpec, EntryId,
    EntryKind, FormatId, Method, SecretBytes,
};
use tuckvyn_format::FormatRegistry;
use tuckvyn_format_zip::ZipFormat;

/// Display order declared by `FormatId::ALL`, restricted to the formats
/// registered in this build (RAR has no factory).
const EXPECTED_ORDER: [FormatId; 12] = [
    FormatId::Zip,
    FormatId::SevenZ,
    FormatId::Tar,
    FormatId::Gz,
    FormatId::Bz2,
    FormatId::Xz,
    FormatId::Zstd,
    FormatId::Lz4,
    FormatId::TarGz,
    FormatId::TarBz2,
    FormatId::TarXz,
    FormatId::TarZst,
];

fn provider() -> Arc<dyn tuckvyn_codec::CodecProvider> {
    Arc::new(HpCodec)
}

fn create_ctx(temp: &Path) -> CreateCtx {
    CreateCtx {
        temp_path: temp.to_path_buf(),
        codec: provider(),
    }
}

fn open_ctx(password: Option<SecretBytes>) -> OpenCtx {
    OpenCtx {
        password,
        read_only: true,
        codec: provider(),
        decode_hint: None,
    }
}

fn write_file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn compress(enc: CodecEncoder, data: &[u8]) -> Vec<u8> {
    let mut enc = enc;
    enc.write_all(data).unwrap();
    enc.finish().unwrap();
    let mut out = Vec::new();
    enc.read_to_end(&mut out).unwrap();
    out
}

#[test]
fn registry_lists_all_formats_in_display_order() {
    let reg = FormatRegistry::new();
    let ids: Vec<FormatId> = reg.formats().iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, EXPECTED_ORDER);
    assert_eq!(reg.factories().len(), EXPECTED_ORDER.len());

    for (id, caps) in reg.formats() {
        assert!(caps.can_read, "{id:?} must be readable");
        let reported = reg
            .capabilities(id)
            .expect("registered format has capabilities");
        assert_eq!(reported.can_read, caps.can_read);
        assert_eq!(reported.can_write, caps.can_write);
        assert_eq!(reported.supports_aes256_write, caps.supports_aes256_write);
        let factory = reg.factory_for(id).expect("factory registered");
        assert_eq!(factory.id(), id);
        assert_eq!(factory.capabilities().can_read, caps.can_read);
        assert_eq!(factory.capabilities().can_write, caps.can_write);
    }

    // Pure-Rust read-only formats: open for reading, refuse creation.
    for id in [
        FormatId::TarBz2,
        FormatId::TarXz,
        FormatId::TarZst,
        FormatId::Bz2,
        FormatId::Xz,
        FormatId::Zstd,
        FormatId::Lz4,
    ] {
        let caps = reg.capabilities(id).unwrap();
        assert!(caps.can_read, "{id:?}");
        assert!(!caps.can_write, "{id:?} must be read-only");
    }
    for id in [
        FormatId::Zip,
        FormatId::SevenZ,
        FormatId::Tar,
        FormatId::TarGz,
        FormatId::Gz,
    ] {
        assert!(
            reg.capabilities(id).unwrap().can_write,
            "{id:?} must be writable"
        );
    }

    // RAR is not implemented in this build: no factory, no capabilities.
    assert!(reg.factory_for(FormatId::Rar).is_none());
    assert!(reg.capabilities(FormatId::Rar).is_none());
    assert!(!ids.contains(&FormatId::Rar));

    // A few method declarations worth pinning down.
    let zip = reg.capabilities(FormatId::Zip).unwrap();
    assert!(zip.read_methods.contains(&Method::Store));
    assert!(zip.read_methods.contains(&Method::Deflate));
    assert!(zip.write_methods.contains(&Method::Store));
    assert!(zip.write_methods.contains(&Method::Deflate));
    assert!(zip.supports_aes256_write);
    let targz = reg.capabilities(FormatId::TarGz).unwrap();
    assert!(targz.write_methods == [Method::Deflate]);
    let lz4 = reg.capabilities(FormatId::Lz4).unwrap();
    assert!(!lz4.can_write);
    assert!(lz4.read_methods == [Method::Lz4]);
}

#[test]
fn create_probe_and_open_roundtrip_for_writable_formats() {
    let reg = FormatRegistry::new();
    let dir = tempfile::tempdir().unwrap();
    let payload = b"registry roundtrip payload ".repeat(200);
    let src = write_file(dir.path(), "input.txt", &payload);

    for (format, filename) in [
        (FormatId::Zip, "a.zip"),
        (FormatId::SevenZ, "a.7z"),
        (FormatId::Tar, "a.tar"),
        (FormatId::TarGz, "a.tar.gz"),
        (FormatId::Gz, "a.txt.gz"),
    ] {
        let temp = dir.path().join(format!("{filename}.partial"));
        let archive = dir.path().join(filename);
        let spec = CreateSpec::new(format);

        let mut writer = reg
            .create(&archive, &spec, &create_ctx(&temp))
            .unwrap_or_else(|e| panic!("create {format:?}: {e}"));
        assert_eq!(writer.format(), format);
        writer
            .add(AddSource::new(&src), AddSpec::default())
            .unwrap_or_else(|e| panic!("add {format:?}: {e}"));
        let summary = writer
            .finish()
            .unwrap_or_else(|e| panic!("finish {format:?}: {e}"));
        assert_eq!(summary.entries, 1, "{format:?}");
        assert_eq!(summary.bytes_in, payload.len() as u64, "{format:?}");
        fs::rename(&temp, &archive).unwrap();

        let factory = reg
            .probe(&archive)
            .unwrap_or_else(|e| panic!("probe {filename}: {e}"));
        assert_eq!(factory.id(), format, "{filename}");

        let mut reader = reg
            .open(&archive, &open_ctx(None))
            .unwrap_or_else(|e| panic!("open {filename}: {e}"));
        assert_eq!(reader.format(), format, "{filename}");
        assert_eq!(reader.len(), 1, "{filename}");
        assert!(!reader.is_empty(), "{filename}");
        let entries: Vec<_> = reader
            .iter_entries()
            .collect::<Result<Vec<_>, _>>()
            .unwrap_or_else(|e| panic!("entries {filename}: {e}"));
        assert_eq!(entries.len(), 1, "{filename}");
        assert!(
            matches!(entries[0].kind, EntryKind::File),
            "{filename}: {:?}",
            entries[0].kind
        );
        assert_eq!(entries[0].id, EntryId(0), "{filename}");
        let mut stream = reader
            .open_entry(entries[0].id)
            .unwrap_or_else(|e| panic!("open_entry {filename}: {e}"));
        let mut out = Vec::new();
        stream.read_to_end(&mut out).unwrap();
        assert_eq!(out, payload, "{filename}");
    }
}

#[test]
fn read_only_formats_reject_creation_with_unsupported_feature() {
    let reg = FormatRegistry::new();
    let dir = tempfile::tempdir().unwrap();
    for format in [
        FormatId::TarBz2,
        FormatId::TarXz,
        FormatId::TarZst,
        FormatId::Bz2,
        FormatId::Xz,
        FormatId::Zstd,
        FormatId::Lz4,
        FormatId::Rar,
    ] {
        let temp = dir.path().join("out.partial");
        let archive = dir.path().join("out.bin");
        let spec = CreateSpec::new(format);
        let err = match reg.create(&archive, &spec, &create_ctx(&temp)) {
            Ok(_) => panic!("creating {format:?} must fail"),
            Err(e) => e,
        };
        assert!(
            matches!(err, ArchiveError::UnsupportedFeature(_)),
            "{format:?}: expected UnsupportedFeature, got {err:?}"
        );
        assert_eq!(err.code().as_str(), "E_UNSUPPORTED_FEATURE", "{format:?}");
        assert!(
            !temp.exists(),
            "{format:?} must not leave a temp file behind"
        );
        assert!(!archive.exists(), "{format:?}");
    }
}

#[test]
fn encrypted_zip_create_and_open_through_registry() {
    let reg = FormatRegistry::new();
    let dir = tempfile::tempdir().unwrap();
    let payload = b"registry encrypted payload ".repeat(100);
    let src = write_file(dir.path(), "secret.txt", &payload);
    let temp = dir.path().join("secret.zip.partial");
    let archive = dir.path().join("secret.zip");

    let mut spec = CreateSpec::new(FormatId::Zip);
    spec.encrypt = Some(EncryptionSpec {
        kind: EncryptionKind::Aes256,
        password: SecretBytes::from_password("registry-pass"),
    });
    let mut writer = reg.create(&archive, &spec, &create_ctx(&temp)).unwrap();
    writer
        .add(AddSource::new(&src), AddSpec::default())
        .unwrap();
    let summary = writer.finish().unwrap();
    assert_eq!(summary.entries, 1);
    fs::rename(&temp, &archive).unwrap();

    assert_eq!(reg.probe(&archive).unwrap().id(), FormatId::Zip);

    // No password: the entry cannot be opened.
    let mut reader = reg.open(&archive, &open_ctx(None)).unwrap();
    let entry = reader.entry(EntryId(0)).unwrap();
    assert_eq!(entry.encrypted, Some(EncryptionKind::Aes256));
    let err = match reader.open_entry(EntryId(0)) {
        Ok(_) => panic!("opening an AES entry without a password must fail"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err,
            ArchiveError::PasswordRequired | ArchiveError::WrongPassword
        ),
        "{err:?}"
    );

    // Correct password decrypts.
    let mut reader = reg
        .open(
            &archive,
            &open_ctx(Some(SecretBytes::from_password("registry-pass"))),
        )
        .unwrap();
    let mut stream = reader.open_entry(EntryId(0)).unwrap();
    let mut out = Vec::new();
    stream.read_to_end(&mut out).unwrap();
    assert_eq!(out, payload);

    // Wrong password is rejected.
    let mut reader = reg
        .open(
            &archive,
            &open_ctx(Some(SecretBytes::from_password("wrong-pass"))),
        )
        .unwrap();
    let err = match reader.open_entry(EntryId(0)) {
        Ok(_) => panic!("opening an AES entry with a wrong password must fail"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err,
            ArchiveError::PasswordRequired
                | ArchiveError::WrongPassword
                | ArchiveError::CorruptArchive { .. }
        ),
        "{err:?}"
    );
}

#[test]
fn read_only_compressed_formats_open_through_registry() {
    let reg = FormatRegistry::new();
    let dir = tempfile::tempdir().unwrap();
    let payload = b"compressed registry payload ".repeat(150);
    let src = write_file(dir.path(), "input.txt", &payload);

    // Build a tar archive through the registry, then compress its bytes with
    // the codec provider to obtain tar.bz2 / tar.xz / tar.zst archives.
    let tar_temp = dir.path().join("inner.tar.partial");
    let tar_path = dir.path().join("inner.tar");
    let mut writer = reg
        .create(
            &tar_path,
            &CreateSpec::new(FormatId::Tar),
            &create_ctx(&tar_temp),
        )
        .unwrap();
    writer
        .add(AddSource::new(&src), AddSpec::default())
        .unwrap();
    writer.finish().unwrap();
    fs::rename(&tar_temp, &tar_path).unwrap();
    let tar_bytes = fs::read(&tar_path).unwrap();

    let codec = provider();
    let bz2 = compress(codec.bzip2_encoder(6).unwrap(), &tar_bytes);
    let xz = compress(codec.xz_encoder(XzOpts { preset: 1 }).unwrap(), &tar_bytes);
    let zst = compress(codec.zstd_encoder(3).unwrap(), &tar_bytes);

    for (name, bytes, expected_format) in [
        ("inner.tar.bz2", bz2, FormatId::TarBz2),
        ("inner.tar.xz", xz, FormatId::TarXz),
        ("inner.tar.zst", zst, FormatId::TarZst),
    ] {
        let archive = write_file(dir.path(), name, &bytes);
        assert_eq!(reg.probe(&archive).unwrap().id(), expected_format, "{name}");
        let mut reader = reg
            .open(&archive, &open_ctx(None))
            .unwrap_or_else(|e| panic!("open {name}: {e}"));
        assert_eq!(reader.format(), expected_format, "{name}");
        let entries: Vec<_> = reader
            .iter_entries()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(entries.len(), 1, "{name}");
        assert!(matches!(entries[0].kind, EntryKind::File), "{name}");
        let mut stream = reader.open_entry(entries[0].id).unwrap();
        let mut out = Vec::new();
        stream.read_to_end(&mut out).unwrap();
        assert_eq!(out, payload, "{name}");
    }

    // Single-stream read-only formats: bz2 / xz / zst of a plain file.
    let bz2_stream = compress(codec.bzip2_encoder(6).unwrap(), &payload);
    let xz_stream = compress(codec.xz_encoder(XzOpts { preset: 1 }).unwrap(), &payload);
    let zst_stream = compress(codec.zstd_encoder(3).unwrap(), &payload);
    let lz4_stream = compress(codec.lz4_frame_encoder().unwrap(), &payload);
    for (name, bytes, expected_format) in [
        ("data.txt.bz2", bz2_stream, FormatId::Bz2),
        ("data.txt.xz", xz_stream, FormatId::Xz),
        ("data.txt.zst", zst_stream, FormatId::Zstd),
        ("data.txt.lz4", lz4_stream, FormatId::Lz4),
    ] {
        let archive = write_file(dir.path(), name, &bytes);
        assert_eq!(reg.probe(&archive).unwrap().id(), expected_format, "{name}");
        let mut reader = reg
            .open(&archive, &open_ctx(None))
            .unwrap_or_else(|e| panic!("open {name}: {e}"));
        assert_eq!(reader.format(), expected_format, "{name}");
        let entries: Vec<_> = reader
            .iter_entries()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(entries.len(), 1, "{name}");
        assert!(matches!(entries[0].kind, EntryKind::File), "{name}");
        let mut stream = reader.open_entry(entries[0].id).unwrap();
        let mut out = Vec::new();
        stream.read_to_end(&mut out).unwrap();
        assert_eq!(out, &payload[..], "{name}");
    }
}

#[test]
fn probe_prefers_magic_bytes_over_extension() {
    let reg = FormatRegistry::new();
    let dir = tempfile::tempdir().unwrap();

    let mut tar_header = vec![0u8; 512];
    tar_header[..8].copy_from_slice(b"file.txt");
    tar_header[257..262].copy_from_slice(b"ustar");

    let cases: Vec<(&str, Vec<u8>, FormatId)> = vec![
        (
            "blob.bin",
            vec![0x50, 0x4B, 0x03, 0x04, 0, 0, 0, 0],
            FormatId::Zip,
        ),
        (
            "blob.bin",
            vec![0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C, 0, 4],
            FormatId::SevenZ,
        ),
        (
            "blob.bin",
            vec![0x1F, 0x8B, 0x08, 0, 0, 0, 0, 0],
            FormatId::Gz,
        ),
        ("blob.bin", b"BZh91AY&SY".to_vec(), FormatId::Bz2),
        (
            "blob.bin",
            vec![0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00, 0, 0],
            FormatId::Xz,
        ),
        (
            "blob.bin",
            vec![0x28, 0xB5, 0x2F, 0xFD, 0, 0, 0, 0],
            FormatId::Zstd,
        ),
        (
            "blob.bin",
            vec![0x04, 0x22, 0x4D, 0x18, 0, 0, 0, 0],
            FormatId::Lz4,
        ),
        ("blob.bin", tar_header.clone(), FormatId::Tar),
        // A misleading extension loses against real magic.
        (
            "fake.zip",
            vec![0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C, 0, 4],
            FormatId::SevenZ,
        ),
        (
            "fake.tar",
            vec![0x50, 0x4B, 0x03, 0x04, 0, 0, 0, 0],
            FormatId::Zip,
        ),
        // Compound names: the gzip magic plus `.tgz` belongs to tar.gz, not gz.
        (
            "x.tgz",
            vec![0x1F, 0x8B, 0x08, 0, 0, 0, 0, 0],
            FormatId::TarGz,
        ),
        (
            "x.tar.gz",
            vec![0x1F, 0x8B, 0x08, 0, 0, 0, 0, 0],
            FormatId::TarGz,
        ),
        ("x.gz", vec![0x1F, 0x8B, 0x08, 0, 0, 0, 0, 0], FormatId::Gz),
        // Unknown extension + gzip magic falls back to the single-stream reader.
        ("x.bin", vec![0x1F, 0x8B, 0x08, 0, 0, 0, 0, 0], FormatId::Gz),
        ("x.bin", b"BZh91AY&SY".to_vec(), FormatId::Bz2),
    ];
    for (index, (name, bytes, expected)) in cases.iter().enumerate() {
        let path = write_file(dir.path(), &format!("{index}_{name}"), bytes);
        let got = reg
            .probe(&path)
            .unwrap_or_else(|e| panic!("{name} #{index}: {e}"))
            .id();
        assert_eq!(got, *expected, "{name} #{index}");
    }
}

#[test]
fn probe_falls_back_to_extension() {
    let reg = FormatRegistry::new();
    let dir = tempfile::tempdir().unwrap();
    let junk = b"this is definitely not a valid archive payload";
    for (name, expected) in [
        ("fake.zip", FormatId::Zip),
        ("fake.7z", FormatId::SevenZ),
        ("fake.tar", FormatId::Tar),
        ("fake.gz", FormatId::Gz),
        ("fake.bz2", FormatId::Bz2),
        ("fake.xz", FormatId::Xz),
        ("fake.zst", FormatId::Zstd),
        ("fake.lz4", FormatId::Lz4),
        ("fake.tar.gz", FormatId::TarGz),
        ("fake.tgz", FormatId::TarGz),
        ("fake.tar.bz2", FormatId::TarBz2),
        ("fake.tbz2", FormatId::TarBz2),
        ("fake.tar.xz", FormatId::TarXz),
        ("fake.txz", FormatId::TarXz),
        ("fake.tar.zst", FormatId::TarZst),
        ("fake.tzst", FormatId::TarZst),
    ] {
        let path = write_file(dir.path(), name, junk);
        let got = reg
            .probe(&path)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .id();
        assert_eq!(got, expected, "{name}");
    }

    // A known extension with unreadable content still selects the factory;
    // opening it then fails with the factory's own error.
    let fake_zip = write_file(dir.path(), "really-fake.ZIP", junk);
    assert_eq!(reg.probe(&fake_zip).unwrap().id(), FormatId::Zip);
    let err = match reg.open(&fake_zip, &open_ctx(None)) {
        Ok(_) => panic!("opening a fake zip must fail"),
        Err(e) => e,
    };
    assert!(
        !matches!(err, ArchiveError::UnsupportedFormat),
        "expected a content error from the ZIP factory, got {err:?}"
    );

    // Unknown extensions and unsupported formats are rejected.
    for name in ["blob.bin", "blob.rar", "no_extension"] {
        let path = write_file(dir.path(), name, junk);
        let err = match reg.probe(&path) {
            Ok(f) => panic!("{name} unexpectedly probed as {:?}", f.id()),
            Err(e) => e,
        };
        assert!(
            matches!(err, ArchiveError::UnsupportedFormat),
            "{name}: {err:?}"
        );
    }
    let empty = write_file(dir.path(), "empty.bin", b"");
    assert!(matches!(
        reg.probe(&empty),
        Err(ArchiveError::UnsupportedFormat)
    ));
    let empty_tar = write_file(dir.path(), "empty.tar", b"");
    assert_eq!(reg.probe(&empty_tar).unwrap().id(), FormatId::Tar);
}

#[test]
fn probe_missing_file_reports_io_error() {
    let reg = FormatRegistry::new();
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("does-not-exist.zip");
    let err = match reg.probe(&missing) {
        Ok(f) => panic!("unexpected probe hit: {:?}", f.id()),
        Err(e) => e,
    };
    assert!(matches!(err, ArchiveError::Io(_)), "{err:?}");
    let err = match reg.open(&missing, &open_ctx(None)) {
        Ok(_) => panic!("opening a missing file must fail"),
        Err(e) => e,
    };
    assert!(matches!(err, ArchiveError::Io(_)), "{err:?}");
}

#[test]
fn custom_registry_and_factory_lookup() {
    let reg = FormatRegistry::with_factories(vec![Arc::new(ZipFormat)]);
    let formats = reg.formats();
    assert_eq!(formats.len(), 1);
    assert_eq!(formats[0].0, FormatId::Zip);
    assert_eq!(reg.factories().len(), 1);
    assert_eq!(reg.factory_for(FormatId::Zip).unwrap().id(), FormatId::Zip);
    assert!(reg.factory_for(FormatId::Tar).is_none());
    assert!(reg.capabilities(FormatId::Tar).is_none());

    let dir = tempfile::tempdir().unwrap();
    let mut tar_header = vec![0u8; 512];
    tar_header[257..262].copy_from_slice(b"ustar");
    let tar_path = write_file(dir.path(), "a.tar", &tar_header);
    assert!(matches!(
        reg.probe(&tar_path),
        Err(ArchiveError::UnsupportedFormat)
    ));

    // Default is an empty-by-default registry wired the same way as new().
    let empty = FormatRegistry::with_factories(Vec::new());
    assert!(empty.formats().is_empty());
    assert!(matches!(
        empty.probe(&tar_path),
        Err(ArchiveError::UnsupportedFormat)
    ));
}
