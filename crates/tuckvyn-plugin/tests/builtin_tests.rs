//! Built-in registry: existing ZIP/TAR/GZ/7z support exposed as built-in
//! plugin entries, with format detection and routing through the same
//! `tuckvyn-format` registry the app uses for opening archives.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::registry;
use tuckvyn_core::FormatId;
use tuckvyn_plugin::{BUILTIN_PLUGINS, builtin_capabilities, builtin_plugin, route_format};

fn write(root: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = root.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn tar_header() -> Vec<u8> {
    let mut header = vec![0u8; 1024];
    header[257..262].copy_from_slice(b"ustar");
    header
}

const GZIP: &[u8] = &[0x1f, 0x8b, 0x08, 0x00, 0, 0, 0, 0, 0, 0];
const BZIP2: &[u8] = b"BZh91AY&SY";
const XZ: &[u8] = &[0xfd, b'7', b'z', b'X', b'Z', 0x00];
const ZSTD: &[u8] = &[0x28, 0xb5, 0x2f, 0xfd];
const LZ4: &[u8] = &[0x04, 0x22, 0x4d, 0x18];
const SEVENZ: &[u8] = &[0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c];
const ZIP: &[u8] = b"PK\x03\x04";

#[test]
fn builtin_registry_exposes_the_existing_archive_formats() {
    let plugins = BUILTIN_PLUGINS;
    let ids: Vec<&str> = plugins.iter().map(|plugin| plugin.id).collect();
    assert_eq!(
        ids,
        ["builtin.zip", "builtin.tar", "builtin.gz", "builtin.7z"]
    );

    for plugin in plugins {
        assert!(
            builtin_plugin(plugin.id).is_some(),
            "{} should be resolvable",
            plugin.id
        );
        assert!(
            !plugin.formats.is_empty(),
            "{} must cover at least one format",
            plugin.id
        );
        assert!(!plugin.name.is_empty());
        assert_eq!(route_format(plugin.formats[0]), Some(plugin.id));
    }
    assert!(builtin_plugin("builtin.nope").is_none());
    assert!(builtin_plugin("mock-good").is_none());

    let tar = builtin_plugin("builtin.tar").unwrap();
    assert_eq!(
        tar.formats,
        [
            FormatId::Tar,
            FormatId::TarGz,
            FormatId::TarBz2,
            FormatId::TarXz,
            FormatId::TarZst
        ]
    );
    let gz = builtin_plugin("builtin.gz").unwrap();
    assert_eq!(
        gz.formats,
        [
            FormatId::Gz,
            FormatId::Bz2,
            FormatId::Xz,
            FormatId::Zstd,
            FormatId::Lz4
        ]
    );
}

#[test]
fn every_supported_format_routes_to_exactly_one_builtin_plugin() {
    let routes: [(FormatId, Option<&str>); 13] = [
        (FormatId::Zip, Some("builtin.zip")),
        (FormatId::Tar, Some("builtin.tar")),
        (FormatId::TarGz, Some("builtin.tar")),
        (FormatId::TarBz2, Some("builtin.tar")),
        (FormatId::TarXz, Some("builtin.tar")),
        (FormatId::TarZst, Some("builtin.tar")),
        (FormatId::Gz, Some("builtin.gz")),
        (FormatId::Bz2, Some("builtin.gz")),
        (FormatId::Xz, Some("builtin.gz")),
        (FormatId::Zstd, Some("builtin.gz")),
        (FormatId::Lz4, Some("builtin.gz")),
        (FormatId::SevenZ, Some("builtin.7z")),
        (FormatId::Rar, None),
    ];
    for (format, expected) in routes {
        assert_eq!(route_format(format), expected, "routing for {format:?}");
    }
}

#[test]
fn builtin_capabilities_are_aggregated_from_format_factories() {
    let formats = tuckvyn_format::FormatRegistry::new();
    for id in ["builtin.zip", "builtin.tar", "builtin.gz", "builtin.7z"] {
        let plugin = builtin_plugin(id).unwrap();
        let caps = builtin_capabilities(plugin, &formats);
        assert!(caps.read && caps.list && caps.extract, "{id}: {caps:?}");
        assert!(caps.any());
    }
    let zip = builtin_capabilities(builtin_plugin("builtin.zip").unwrap(), &formats);
    assert!(zip.write, "zip supports creation");
    let sevenz = builtin_capabilities(builtin_plugin("builtin.7z").unwrap(), &formats);
    assert!(
        sevenz.write,
        "7z supports creation through the sevenz writer"
    );
    let tar = builtin_capabilities(builtin_plugin("builtin.tar").unwrap(), &formats);
    assert!(tar.write, "tar supports creation");
    let gz = builtin_capabilities(builtin_plugin("builtin.gz").unwrap(), &formats);
    assert!(gz.write, "gz supports creation");
}

#[test]
fn builtin_plugin_entries_report_routed_capabilities() {
    let temp = tempfile::tempdir().unwrap();
    let registry = registry(temp.path());
    let find = |id: &str| {
        registry
            .list()
            .into_iter()
            .find(|plugin| plugin.id == id)
            .unwrap_or_else(|| panic!("{id} listed"))
    };
    assert_eq!(find("builtin.zip").capabilities, "read,list,extract,write");
    assert_eq!(find("builtin.tar").capabilities, "read,list,extract,write");
    assert_eq!(find("builtin.gz").capabilities, "read,list,extract,write");
    assert_eq!(find("builtin.7z").capabilities, "read,list,extract,write");
}

#[test]
fn probe_builtin_detects_formats_by_magic_and_name() {
    let temp = tempfile::tempdir().unwrap();
    let registry = registry(temp.path());
    let mut zip = ZIP.to_vec();
    zip.extend_from_slice(&[0u8; 32]);

    let cases: [(&str, &[u8], FormatId, &str); 13] = [
        ("sample.zip", &zip, FormatId::Zip, "builtin.zip"),
        ("sample.7z", SEVENZ, FormatId::SevenZ, "builtin.7z"),
        ("sample.tar", &tar_header(), FormatId::Tar, "builtin.tar"),
        ("sample.tar.gz", GZIP, FormatId::TarGz, "builtin.tar"),
        ("sample.tgz", GZIP, FormatId::TarGz, "builtin.tar"),
        ("sample.gz", GZIP, FormatId::Gz, "builtin.gz"),
        ("sample.bz2", BZIP2, FormatId::Bz2, "builtin.gz"),
        ("sample.tar.bz2", BZIP2, FormatId::TarBz2, "builtin.tar"),
        ("sample.xz", XZ, FormatId::Xz, "builtin.gz"),
        ("sample.tar.xz", XZ, FormatId::TarXz, "builtin.tar"),
        ("sample.zst", ZSTD, FormatId::Zstd, "builtin.gz"),
        ("sample.tar.zst", ZSTD, FormatId::TarZst, "builtin.tar"),
        ("sample.lz4", LZ4, FormatId::Lz4, "builtin.gz"),
    ];
    for (name, bytes, format, plugin_id) in cases {
        let path = write(temp.path(), name, bytes);
        let probe = registry
            .probe_builtin(&path)
            .unwrap_or_else(|error| panic!("probe {name}: {error}"))
            .unwrap_or_else(|| panic!("probe {name}: expected a detected format"));
        assert_eq!(probe.format, format, "format for {name}");
        assert_eq!(probe.plugin_id, plugin_id, "plugin routing for {name}");
    }

    // Magic beats a misleading single-stream extension: .tgz is a TAR archive.
    let tgz_named_gz = write(temp.path(), "actually-tar.tgz", GZIP);
    assert_eq!(
        registry
            .probe_builtin(&tgz_named_gz)
            .unwrap()
            .unwrap()
            .plugin_id,
        "builtin.tar"
    );

    // Unrecognised content and unknown names route nowhere.
    let plain = write(temp.path(), "notes.txt", b"plain text, no archive magic");
    assert!(registry.probe_builtin(&plain).unwrap().is_none());
    let plain_unknown = write(temp.path(), "blob.dat", b"plain text, no archive magic");
    assert!(registry.probe_builtin(&plain_unknown).unwrap().is_none());
}

#[test]
fn probe_builtin_uses_extension_hint_only_when_magic_is_missing() {
    let temp = tempfile::tempdir().unwrap();
    let registry = registry(temp.path());

    for (name, format, plugin_id) in [
        ("weak.zip", FormatId::Zip, "builtin.zip"),
        ("weak.7z", FormatId::SevenZ, "builtin.7z"),
        ("weak.tar", FormatId::Tar, "builtin.tar"),
        ("weak.gz", FormatId::Gz, "builtin.gz"),
        ("weak.tar.gz", FormatId::TarGz, "builtin.tar"),
    ] {
        let path = write(temp.path(), name, b"this is not really an archive");
        let probe = registry
            .probe_builtin(&path)
            .unwrap()
            .unwrap_or_else(|| panic!("{name} should get a weak extension match"));
        assert_eq!(probe.format, format, "{name}");
        assert_eq!(probe.plugin_id, plugin_id, "{name}");
    }

    let error = registry
        .probe_builtin(&temp.path().join("missing.zip"))
        .expect_err("missing archive must be an I/O error");
    assert_eq!(error.code(), "E_PLUGIN_IO", "{error}");
}
