//! Manifest model and path-safety tests: illegal `plugin.toml` files,
//! manifest/archive entry path validation and entry resolution confinement.

use std::fs;
use std::path::Path;

use tuckvyn_plugin::{
    ABI_VERSION, Capabilities, Manifest, PluginError, PluginKind, resolve_entry,
    validate_archive_entry, validate_entry_path, validate_id,
};

const BASE: &str = r#"id = "sample"
name = "Sample Plugin"
version = "1.2.3"
abi = "1"
kind = "archive"
capabilities = { read = true, list = true, extract = true }
entry = "bin/sample"
"#;

fn parse(text: &str) -> Result<Manifest, PluginError> {
    Manifest::parse(text, Path::new("plugin.toml"))
}

fn with_line(key: &str, value: &str) -> String {
    let mut lines: Vec<String> = BASE
        .lines()
        .filter(|line| {
            !line.starts_with(&format!("{key} ")) && !line.starts_with(&format!("{key}="))
        })
        .map(str::to_owned)
        .collect();
    lines.push(format!("{key} = {value}"));
    lines.join("\n") + "\n"
}

fn without_field(key: &str) -> String {
    BASE.lines()
        .filter(|line| {
            !line.starts_with(&format!("{key} ")) && !line.starts_with(&format!("{key}="))
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

#[test]
fn parses_a_complete_manifest() {
    let manifest = parse(BASE).expect("valid manifest");
    assert_eq!(manifest.id, "sample");
    assert_eq!(manifest.name, "Sample Plugin");
    assert_eq!(manifest.version, "1.2.3");
    assert_eq!(manifest.abi, "1");
    assert_eq!(manifest.abi, ABI_VERSION);
    assert_eq!(manifest.kind, PluginKind::Archive);
    assert_eq!(
        manifest.capabilities,
        Capabilities {
            read: true,
            list: true,
            extract: true,
            write: false
        }
    );
    assert_eq!(manifest.entry, "bin/sample");
    assert_eq!(manifest.description, None);
    assert_eq!(manifest.homepage, None);
    assert_eq!(manifest.license, None);
    assert_eq!(manifest.capabilities.summary(), "read,list,extract");
}

#[test]
fn parses_optional_fields_and_all_kinds() {
    let text = r#"id = "full-plugin"
name = "Full"
version = "0.1.0-beta.1+build.5"
abi = "1"
kind = "codec"
capabilities = { read = true, write = true }
entry = "codec"
description = "A codec"
homepage = "https://example.invalid/full"
license = "Apache-2.0 OR MIT"
"#;
    let manifest = parse(text).expect("valid codec manifest");
    assert_eq!(manifest.kind, PluginKind::Codec);
    assert_eq!(manifest.capabilities.summary(), "read,write");
    assert_eq!(manifest.description.as_deref(), Some("A codec"));
    assert_eq!(
        manifest.homepage.as_deref(),
        Some("https://example.invalid/full")
    );
    assert_eq!(manifest.license.as_deref(), Some("Apache-2.0 OR MIT"));

    let action = with_line("kind", "\"action\"").replace(
        "capabilities = { read = true, list = true, extract = true }",
        "capabilities = { read = true }",
    );
    let manifest = parse(&action).expect("action plugin with read only");
    assert_eq!(manifest.kind, PluginKind::Action);
    assert_eq!(manifest.kind.as_str(), "action");
    assert_eq!(PluginKind::Archive.as_str(), "archive");
    assert_eq!(PluginKind::Codec.as_str(), "codec");
}

#[test]
fn rejects_malformed_toml() {
    let error = parse("id = \"sample\nname = ").expect_err("broken TOML");
    assert_eq!(error.code(), "E_PLUGIN_MANIFEST");
    assert!(error.to_string().contains("plugin.toml"), "{error}");

    let error = parse("this is not toml at all").expect_err("garbage");
    assert_eq!(error.code(), "E_PLUGIN_MANIFEST");

    let error = parse("").expect_err("empty manifest");
    assert_eq!(error.code(), "E_PLUGIN_MANIFEST");
}

#[test]
fn rejects_each_missing_required_field() {
    for field in [
        "id",
        "name",
        "version",
        "abi",
        "kind",
        "capabilities",
        "entry",
    ] {
        let text = without_field(field);
        let error = parse(&text).expect_err(&format!("missing {field} must be rejected"));
        assert_eq!(error.code(), "E_PLUGIN_MANIFEST", "field {field}: {error}");
        assert!(
            error.to_string().contains(field),
            "message for missing {field} should name the field: {error}"
        );
    }
}

#[test]
fn rejects_invalid_ids() {
    let too_long = "a".repeat(65);
    for id in [
        "Sample",
        "has space",
        "..",
        "../evil",
        "a/b",
        "a\\b",
        "builtin.zip",
        "builtin",
        "trailing.",
        "-leading",
        "",
        too_long.as_str(),
        "é",
    ] {
        let text = with_line("id", &format!("\"{id}\""));
        let error = parse(&text).expect_err(&format!("id {id:?} must be rejected"));
        assert_eq!(error.code(), "E_PLUGIN_MANIFEST", "id {id:?}: {error}");
        assert!(error.to_string().contains("id"), "id {id:?}: {error}");
    }

    for ok in [
        "a",
        "a.b",
        "a_b",
        "a-b",
        "0plugin",
        "sample-tar-lister",
        "x.y_z-1",
        "under_score",
    ] {
        validate_id(ok).unwrap_or_else(|message| panic!("id {ok:?} should be valid: {message}"));
    }
    assert!(validate_id("builtin.tar").is_err());
    assert!(validate_id("").is_err());
}

#[test]
fn rejects_invalid_versions_kinds_and_names() {
    for version in ["1.0", "abc", "", "v1.2.3", "1.2.3.4", "1.2"] {
        let text = with_line("version", &format!("\"{version}\""));
        let error = parse(&text).expect_err(&format!("version {version:?} must be rejected"));
        assert_eq!(
            error.code(),
            "E_PLUGIN_MANIFEST",
            "version {version:?}: {error}"
        );
    }

    for kind in ["plugin", "Archive", "", "archivex"] {
        let text = with_line("kind", &format!("\"{kind}\""));
        let error = parse(&text).expect_err(&format!("kind {kind:?} must be rejected"));
        assert_eq!(error.code(), "E_PLUGIN_MANIFEST", "kind {kind:?}: {error}");
    }

    for name in ["", "   ", "has\u{0007}bell"] {
        let text = with_line("name", &format!("\"{name}\""));
        let error = parse(&text).expect_err(&format!("name {name:?} must be rejected"));
        assert_eq!(error.code(), "E_PLUGIN_MANIFEST", "name {name:?}: {error}");
    }
    let long_name = "n".repeat(129);
    assert!(parse(&with_line("name", &format!("\"{long_name}\""))).is_err());
    let max_name = "n".repeat(128);
    assert!(parse(&with_line("name", &format!("\"{max_name}\""))).is_ok());
}

#[test]
fn rejects_empty_or_inconsistent_capabilities() {
    let cases: [(&str, &str, &str); 7] = [
        ("archive", "{}", "at least one"),
        ("archive", "{ list = true }", "require"),
        ("archive", "{ extract = true }", "require"),
        ("codec", "{ read = true, list = true }", "codec"),
        ("codec", "{ read = true, extract = true }", "codec"),
        ("archive", "{ list = true, extract = true }", "require"),
        ("action", "{ list = true }", "require"),
    ];
    for (kind, capabilities, expected) in cases {
        let text = with_line("kind", &format!("\"{kind}\"")).replace(
            "capabilities = { read = true, list = true, extract = true }",
            &format!("capabilities = {capabilities}"),
        );
        let error = parse(&text).expect_err(&format!(
            "kind {kind} with capabilities {capabilities} must be rejected"
        ));
        assert_eq!(error.code(), "E_PLUGIN_MANIFEST");
        assert!(
            error.to_string().contains(expected),
            "kind {kind} caps {capabilities}: expected {expected:?} in {error}"
        );
    }

    // Valid combinations.
    for (kind, capabilities) in [
        ("archive", "{ read = true }"),
        ("archive", "{ write = true }"),
        ("archive", "{ read = true, write = true }"),
        ("codec", "{ read = true, write = true }"),
        ("codec", "{ write = true }"),
        (
            "action",
            "{ read = true, list = true, extract = true, write = true }",
        ),
    ] {
        let text = with_line("kind", &format!("\"{kind}\"")).replace(
            "capabilities = { read = true, list = true, extract = true }",
            &format!("capabilities = {capabilities}"),
        );
        parse(&text)
            .unwrap_or_else(|error| panic!("{kind} {capabilities} should be valid: {error}"));
    }
}

#[test]
fn rejects_empty_abi_and_invalid_optional_fields() {
    let error = parse(&with_line("abi", "\"\"")).expect_err("empty abi");
    assert_eq!(error.code(), "E_PLUGIN_MANIFEST");

    // A future ABI still parses; compatibility is decided by discovery/host.
    let future = parse(&with_line("abi", "\"2\"")).expect("future ABI is a valid manifest");
    assert_eq!(future.abi, "2");
    assert_ne!(future.abi, ABI_VERSION);

    for (key, value) in [
        ("description", "\"   \""),
        ("license", "\"\""),
        ("homepage", "\"ftp://example.invalid/x\""),
        ("homepage", "\"example.invalid\""),
        ("description", "\"bad\\u0007value\""),
        ("license", "\"bad\\u0007value\""),
    ] {
        let error =
            parse(&with_line(key, value)).expect_err(&format!("{key} = {value} must be rejected"));
        assert_eq!(
            error.code(),
            "E_PLUGIN_MANIFEST",
            "{key} = {value}: {error}"
        );
    }

    assert!(parse(&with_line("homepage", "\"https://example.invalid\"")).is_ok());
    assert!(parse(&with_line("homepage", "\"http://example.invalid\"")).is_ok());
    assert!(parse(&with_line("license", "\"MIT\"")).is_ok());
}

#[test]
fn rejects_unsafe_manifest_entry_paths() {
    let unsafe_entries = [
        "../x",
        "..",
        "/abs",
        "C:\\x",
        "a\\b",
        "a/../b",
        "./a",
        "a/./b",
        "a//b",
        "",
        "a:b",
        "a\u{0000}b",
        "\\\\server\\share",
        "bin/../../x",
    ];
    for entry in unsafe_entries {
        let error =
            validate_entry_path(entry).expect_err(&format!("entry {entry:?} must be rejected"));
        assert_eq!(error.code(), "E_PLUGIN_PATH", "entry {entry:?}: {error}");
        let escaped = entry.replace('\\', "\\\\").replace('\u{0000}', "\\u0000");
        let text = with_line("entry", &format!("\"{escaped}\""));
        let error = parse(&text).expect_err(&format!("manifest entry {entry:?} must be rejected"));
        assert_eq!(error.code(), "E_PLUGIN_PATH", "entry {entry:?}: {error}");
    }

    for entry in [
        "plugin",
        "bin/plugin",
        "target/release/sample-tar-lister",
        "a.b-c_d",
    ] {
        validate_entry_path(entry).unwrap_or_else(|error| panic!("entry {entry:?}: {error}"));
    }
}

#[test]
fn validates_archive_entry_paths_for_read() {
    for bad in [
        "",
        "..",
        "../x",
        "a/../b",
        "a/..",
        "/abs",
        "\\abs",
        "C:/x",
        "c:x",
        "a\\..\\b",
        ".",
        "a/./b",
        "a\u{0001}b",
        "\\\\server\\share\\file",
    ] {
        let error = validate_archive_entry(bad)
            .expect_err(&format!("archive entry {bad:?} must be rejected"));
        assert_eq!(error.code(), "E_PLUGIN_PATH", "entry {bad:?}: {error}");
    }
    let too_long = "a".repeat(4097);
    assert_eq!(
        validate_archive_entry(&too_long).unwrap_err().code(),
        "E_PLUGIN_PATH"
    );

    for good in [
        "a.txt",
        "dir/file.txt",
        "dir/../x".split("/../").next().unwrap(),
        "unicode-文件.txt",
    ] {
        validate_archive_entry(good)
            .unwrap_or_else(|error| panic!("archive entry {good:?} should be accepted: {error}"));
    }
}

#[test]
fn resolve_entry_confines_the_entry_to_the_plugin_directory() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("plugin");
    fs::create_dir_all(dir.join("bin")).unwrap();
    let exe = dir.join("bin").join("sample");
    fs::write(&exe, b"binary").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let resolved = resolve_entry(&dir, "bin/sample").expect("entry resolves");
    assert!(resolved.ends_with("sample"), "{}", resolved.display());
    assert!(resolved.starts_with(fs::canonicalize(&dir).unwrap()));

    let error = resolve_entry(&dir, "bin/missing").expect_err("missing entry");
    assert_eq!(error.code(), "E_PLUGIN_ENTRY", "{error}");

    let error = resolve_entry(&dir, "../outside").expect_err("escaping entry");
    assert_eq!(error.code(), "E_PLUGIN_PATH", "{error}");

    let error = resolve_entry(&dir, "bin").expect_err("directory is not an entry");
    assert_eq!(error.code(), "E_PLUGIN_ENTRY", "{error}");

    let error = resolve_entry(&dir, "/etc/passwd").expect_err("absolute entry");
    assert_eq!(error.code(), "E_PLUGIN_PATH", "{error}");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let plain = dir.join("bin").join("not-executable");
        fs::write(&plain, b"binary").unwrap();
        fs::set_permissions(&plain, fs::Permissions::from_mode(0o644)).unwrap();
        let error = resolve_entry(&dir, "bin/not-executable").expect_err("non-executable entry");
        assert_eq!(error.code(), "E_PLUGIN_ENTRY", "{error}");
    }
}

#[test]
fn resolve_entry_rejects_symlinks_that_escape_the_plugin_directory() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("plugin");
    fs::create_dir_all(&dir).unwrap();
    let outside = temp.path().join("outside-binary");
    fs::write(&outside, b"outside").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&outside, fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink(&outside, dir.join("link")).unwrap();
        let error = resolve_entry(&dir, "link").expect_err("escaping symlink");
        assert_eq!(error.code(), "E_PLUGIN_PATH", "{error}");
        assert!(error.to_string().contains("outside"), "{error}");

        // A symlink that stays inside the plugin directory is fine.
        let inside = dir.join("real");
        fs::write(&inside, b"inside").unwrap();
        fs::set_permissions(&inside, fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink(&inside, dir.join("alias")).unwrap();
        let resolved = resolve_entry(&dir, "alias").expect("inside symlink resolves");
        assert!(resolved.ends_with("real"), "{}", resolved.display());
    }
    #[cfg(windows)]
    {
        match std::os::windows::fs::symlink_file(&outside, dir.join("link")) {
            Ok(()) => {
                let error = resolve_entry(&dir, "link").expect_err("escaping symlink");
                assert_eq!(error.code(), "E_PLUGIN_PATH", "{error}");
                assert!(error.to_string().contains("outside"), "{error}");
            }
            Err(error) => {
                eprintln!("SKIP symlink escape assertion: cannot create symlinks here ({error})");
            }
        }
    }
}
