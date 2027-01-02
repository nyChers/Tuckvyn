//! Fixed external-interoperability fixtures (Bandizip 7.36 / 7-Zip 26.07 / Tuckvyn).
//!
//! The default test validates `fixtures/external/manifest.json` and every
//! committed archive without touching the product: paths are relative and
//! safe, sizes/SHA-256 match, binaries stay below 2 MiB, truncated samples are
//! byte-exact 90 % prefixes of their plain counterparts, and the expected
//! behaviour table is complete.
//!
//! The `#[ignore]` test replays the manifest against the Tuckvyn CLI. After
//! task-34 (7z AES-256 password encoding) and task-35 (Bandizip TAR GBK names)
//! every fixture is expected to list/extract/test cleanly with its password;
//! refreshing the archives and manifest is done via
//! `scripts/interop-external.ps1 -UpdateFixtures`.
//!
//! Run the replayed matrix with:
//!   pwsh scripts/interop-external.ps1 -RunRustTest
//! or:
//!   TUCKVYN_CLI_BIN=<cli> cargo test -p tuckvyn-acceptance --test external_interop -- --ignored --nocapture

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use common::{CliOutput, run_cli};
use serde_json::Value;

const MAX_FIXTURE_BYTES: u64 = 2 * 1024 * 1024;
const EXPECTED_PLAIN: usize = 18;
const EXPECTED_ENCRYPTED: usize = 14;
const EXPECTED_TRUNCATED: usize = 12;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join("external")
}

fn load_manifest() -> Value {
    let path = fixtures_dir().join("manifest.json");
    let text =
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("manifest {} is not JSON: {e}", path.display()))
}

fn str_field<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("manifest field {key:?} missing or not a string in {v}"))
}

fn opt_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn archive_ext(format: &str) -> &'static str {
    match format {
        "zip-store" | "zip-deflate" => ".zip",
        "7z-lzma2" => ".7z",
        "tar" => ".tar",
        "tar-gz" => ".tar.gz",
        "gz" => ".gz",
        other => panic!("unknown format {other:?}"),
    }
}

fn hex_of(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// Pure-Rust SHA-256 so the fixture test needs no extra dependency.
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut out = Vec::with_capacity(32);
    for word in h {
        out.extend_from_slice(&word.to_be_bytes());
    }
    hex_of(&out)
}

fn fnv1a64_hex(data: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn normalize_name(s: &str) -> String {
    let s = s.replace('\\', "/");
    let s = s.trim_start_matches("./");
    s.trim_end_matches('/').to_string()
}

fn is_safe_rel(path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') || path.starts_with('\\') {
        return false;
    }
    if path.contains(':') {
        return false;
    }
    path.split(['/', '\\'])
        .all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

fn collect_tree(root: &Path) -> (BTreeMap<String, Vec<u8>>, BTreeSet<String>) {
    let mut files = BTreeMap::new();
    let mut dirs = BTreeSet::new();
    if !root.exists() {
        return (files, dirs);
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("read_dir extracted") {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            let rel = path
                .strip_prefix(root)
                .expect("path under extract root")
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let meta = fs::symlink_metadata(&path).expect("symlink_metadata");
            if meta.is_dir() {
                dirs.insert(rel);
                stack.push(path);
            } else if meta.is_file() {
                files.insert(rel, fs::read(&path).expect("read extracted file"));
            } else {
                panic!(
                    "unexpected non-regular entry in extracted tree: {}",
                    path.display()
                );
            }
        }
    }
    (files, dirs)
}

fn check_plain_list(
    id: &str,
    out: &CliOutput,
    a: &Value,
    list_names: &str,
    errors: &mut Vec<String>,
) {
    let Some(code) = out.status else {
        errors.push(format!("[{id}] list: no exit code"));
        return;
    };
    if code != 0 {
        errors.push(format!(
            "[{id}] list expected exit 0, got {code}: {}",
            out.describe()
        ));
        return;
    }
    let Some(json) = parse_json(&out.stdout) else {
        errors.push(format!(
            "[{id}] list: stdout has no JSON object: {}",
            out.describe()
        ));
        return;
    };
    let Some(entries) = json.get("entries").and_then(Value::as_array) else {
        errors.push(format!(
            "[{id}] list: JSON has no entries array: {}",
            out.describe()
        ));
        return;
    };
    let mut expected_names: BTreeSet<String> = BTreeSet::new();
    if let Some(files) = a.get("expected_files").and_then(Value::as_array) {
        for f in files {
            expected_names.insert(normalize_name(str_field(f, "path")));
        }
    }
    if let Some(dirs) = a.get("expected_dirs").and_then(Value::as_array) {
        for d in dirs {
            expected_names.insert(normalize_name(d.as_str().expect("dir string")));
        }
    }
    if list_names == "exact" {
        let actual: BTreeSet<String> = entries
            .iter()
            .map(|e| normalize_name(e.get("name").and_then(Value::as_str).unwrap_or("")))
            .collect();
        if actual != expected_names {
            let missing: Vec<&String> = expected_names.difference(&actual).collect();
            let extra: Vec<&String> = actual.difference(&expected_names).collect();
            errors.push(format!(
                "[{id}] list names mismatch: missing={missing:?} extra={extra:?}"
            ));
        }
        if let Some(label) = encryption_label(a) {
            let found = entries
                .iter()
                .any(|e| e.get("encrypted").and_then(Value::as_str) == Some(label));
            if !found {
                errors.push(format!(
                    "[{id}] list: no entry reports encrypted={label} (entries={})",
                    entries.len()
                ));
            }
        }
    } else if list_names == "content-only" {
        // Bandizip TAR/TAR.GZ: Tuckvyn lists the right entry count, but the
        // names are decoded from the wrong code page (known defect). Only the
        // container structure is asserted here.
        if entries.len() != expected_names.len() {
            errors.push(format!(
                "[{id}] list (content-only): expected {} entries, got {}",
                expected_names.len(),
                entries.len()
            ));
        }
    } else {
        errors.push(format!(
            "[{id}] manifest has unknown list_names={list_names:?}"
        ));
    }
}

fn encryption_label(a: &Value) -> Option<&'static str> {
    let format = str_field(a, "format");
    if format.contains("ZipCrypto") {
        Some("ZipCrypto")
    } else if format.contains("AES") {
        Some("AES-256")
    } else {
        None
    }
}

fn parse_json(text: &str) -> Option<Value> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end <= start {
        return None;
    }
    serde_json::from_str(&text[start..=end]).ok()
}

fn combined(out: &CliOutput) -> String {
    format!("{}\n{}", out.stdout, out.stderr)
}

fn assert_no_panic(id: &str, out: &CliOutput, errors: &mut Vec<String>) {
    let c = combined(out);
    if c.contains("panicked at") || out.status == Some(101) {
        errors.push(format!(
            "[{id}] panic detected (exit={:?}): {}",
            out.status,
            out.describe()
        ));
    }
}

fn check_extract_tree(
    id: &str,
    out: &CliOutput,
    a: &Value,
    dir: &Path,
    skip_non_ascii: bool,
    errors: &mut Vec<String>,
) {
    let Some(code) = out.status else {
        errors.push(format!("[{id}] extract: no exit code"));
        return;
    };
    // Known-name-skip is a partial success: exit 3 with the skipped entries
    // accounted for. Every other checked extraction must be a clean exit 0.
    let expected_code = if skip_non_ascii { 3 } else { 0 };
    if code != expected_code {
        errors.push(format!(
            "[{id}] extract expected exit {expected_code}, got {code}: {}",
            out.describe()
        ));
        return;
    }
    let (actual_files, actual_dirs) = collect_tree(dir);
    let expected_files = a
        .get("expected_files")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let expected_dirs: BTreeSet<String> = a
        .get("expected_dirs")
        .and_then(Value::as_array)
        .map(|dirs| {
            dirs.iter()
                .map(|d| normalize_name(d.as_str().expect("dir string")))
                .collect()
        })
        .unwrap_or_default();
    let mut want_files: BTreeSet<String> = BTreeSet::new();
    for f in &expected_files {
        let path = normalize_name(str_field(f, "path"));
        if skip_non_ascii && !path.is_ascii() {
            continue;
        }
        want_files.insert(path.clone());
        match actual_files.get(&path) {
            None => errors.push(format!("[{id}] extract: missing file {path}")),
            Some(bytes) => {
                let want_size = f.get("size").and_then(Value::as_u64).unwrap_or(u64::MAX);
                let want_fnv = str_field(f, "fnv1a64");
                if bytes.len() as u64 != want_size {
                    errors.push(format!(
                        "[{id}] extract: {path} size {} != expected {want_size}",
                        bytes.len()
                    ));
                }
                let got_fnv = fnv1a64_hex(bytes);
                if got_fnv != want_fnv {
                    errors.push(format!(
                        "[{id}] extract: {path} fnv1a64 {got_fnv} != expected {want_fnv}"
                    ));
                }
            }
        }
    }
    for extra in actual_files.keys() {
        if !want_files.contains(extra) {
            errors.push(format!("[{id}] extract: unexpected file {extra}"));
        }
    }
    if actual_dirs != expected_dirs {
        let missing: Vec<&String> = expected_dirs.difference(&actual_dirs).collect();
        let extra: Vec<&String> = actual_dirs.difference(&expected_dirs).collect();
        errors.push(format!(
            "[{id}] extract dirs mismatch: missing={missing:?} extra={extra:?}"
        ));
    }
}

fn check_archive(a: &Value, default_password: &str, errors: &mut Vec<String>) {
    let id = str_field(a, "id");
    let rel = str_field(a, "path");
    let archive = fixtures_dir().join(rel);
    let archive_s = archive.to_string_lossy().into_owned();
    let password = opt_str(a, "password").unwrap_or(default_password);
    let spec = a.get("tuckvyn").expect("tuckvyn spec object");
    let list_spec = str_field(spec, "list");
    let list_names = opt_str(spec, "list_names").unwrap_or("exact");
    let extract_spec = str_field(spec, "extract");
    let test_spec = str_field(spec, "test");
    let password_arg = format!("--password={password}");

    let mut base = vec!["list".to_string(), archive_s.clone(), "--json".to_string()];
    if a.get("password").and_then(Value::as_str).is_some() {
        base.push(password_arg.clone());
    }
    let list_args: Vec<&str> = base.iter().map(String::as_str).collect();
    let list_out = run_cli(&list_args, None);
    assert_no_panic(&format!("{id}/list"), &list_out, errors);

    // --- list ---
    match list_spec {
        "pass" => check_plain_list(id, &list_out, a, list_names, errors),
        "tolerant" => {
            // Tolerant metadata-only read of a truncated TAR/GZ: exit 0 and
            // parseable JSON (payload verification happens in test/extract).
            if list_out.status == Some(0) && parse_json(&list_out.stdout).is_some() {
                // expected
            } else {
                errors.push(format!(
                    "[{id}] tolerant list expected exit 0 + JSON, got: {}",
                    list_out.describe()
                ));
            }
        }
        "wrong-password" => {
            if list_out.status == Some(0) {
                errors.push(format!(
                    "[{id}] list expected wrong-password rejection, got exit 0: {}",
                    list_out.describe()
                ));
            } else if !combined(&list_out).contains("E_WRONG_PASSWORD") {
                errors.push(format!(
                    "[{id}] list wrong-password output lacks E_WRONG_PASSWORD: {}",
                    list_out.describe()
                ));
            }
        }
        "reject-corrupt" => {
            let code = list_out.status.unwrap_or(-1);
            let text = combined(&list_out);
            if !matches!(code, 1 | 3) || !text.contains("E_CORRUPT_ARCHIVE") {
                errors.push(format!(
                    "[{id}] list expected corrupt rejection (exit 1/3 + E_CORRUPT_ARCHIVE), got: {}",
                    list_out.describe()
                ));
            }
        }
        other => errors.push(format!("[{id}] unknown list spec {other:?}")),
    }

    // --- test ---
    let mut test_args = vec!["test".to_string(), archive_s.clone(), "--json".to_string()];
    if a.get("password").and_then(Value::as_str).is_some() {
        test_args.push(password_arg.clone());
    }
    let test_refs: Vec<&str> = test_args.iter().map(String::as_str).collect();
    let test_out = run_cli(&test_refs, None);
    assert_no_panic(&format!("{id}/test"), &test_out, errors);
    match test_spec {
        "pass" => {
            let json = parse_json(&test_out.stdout);
            if test_out.status != Some(0)
                || json
                    .as_ref()
                    .and_then(|j| j.get("ok"))
                    .and_then(Value::as_bool)
                    != Some(true)
            {
                errors.push(format!(
                    "[{id}] test expected exit 0 + ok=true, got: {}",
                    test_out.describe()
                ));
            }
        }
        "wrong-password" => {
            let code = test_out.status.unwrap_or(-1);
            let text = combined(&test_out);
            if !matches!(code, 1 | 3) || !text.contains("E_WRONG_PASSWORD") {
                errors.push(format!(
                    "[{id}] test expected E_WRONG_PASSWORD (exit 1/3), got: {}",
                    test_out.describe()
                ));
            }
        }
        "reject-corrupt" => {
            let code = test_out.status.unwrap_or(-1);
            let text = combined(&test_out);
            if !matches!(code, 1 | 3) || !text.contains("E_CORRUPT_ARCHIVE") {
                errors.push(format!(
                    "[{id}] test expected corrupt rejection (exit 1/3 + E_CORRUPT_ARCHIVE), got: {}",
                    test_out.describe()
                ));
            }
        }
        other => errors.push(format!("[{id}] unknown test spec {other:?}")),
    }

    // --- extract ---
    let tmp = tempfile::tempdir().expect("tempdir for extract");
    let dest = tmp.path().join("out");
    fs::create_dir_all(&dest).expect("create extract dest");
    let dest_s = dest.to_string_lossy().into_owned();
    let mut extract_args = vec![
        "extract".to_string(),
        archive_s.clone(),
        "-C".to_string(),
        dest_s,
        "--json".to_string(),
    ];
    if a.get("password").and_then(Value::as_str).is_some() {
        extract_args.push(password_arg.clone());
    }
    let extract_refs: Vec<&str> = extract_args.iter().map(String::as_str).collect();
    let extract_out = run_cli(&extract_refs, None);
    assert_no_panic(&format!("{id}/extract"), &extract_out, errors);
    match extract_spec {
        "pass" => check_extract_tree(id, &extract_out, a, &dest, false, errors),
        "known-name-skip" => {
            let code = extract_out.status.unwrap_or(-1);
            let text = combined(&extract_out);
            let json = parse_json(&extract_out.stdout);
            let skipped = json
                .as_ref()
                .and_then(|j| j.get("entries_skipped"))
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let has_warning = json
                .as_ref()
                .and_then(|j| j.get("warnings"))
                .and_then(Value::as_array)
                .map(|w| {
                    w.iter().any(|x| {
                        x.as_str()
                            .unwrap_or("")
                            .contains("E_SECURITY_WINDOWS_NAME_INVALID")
                    })
                })
                .unwrap_or(false);
            if code != 3
                || skipped < 1
                || !has_warning
                || !text.contains("E_SECURITY_WINDOWS_NAME_INVALID")
            {
                errors.push(format!(
                    "[{id}] extract expected documented known-name-skip (exit 3, entries_skipped>=1, E_SECURITY_WINDOWS_NAME_INVALID), got: {}",
                    extract_out.describe()
                ));
            } else {
                check_extract_tree(id, &extract_out, a, &dest, true, errors);
            }
        }
        "wrong-password" => {
            let code = extract_out.status.unwrap_or(-1);
            let text = combined(&extract_out);
            if !matches!(code, 1 | 3) || !text.contains("E_WRONG_PASSWORD") {
                errors.push(format!(
                    "[{id}] extract expected E_WRONG_PASSWORD (exit 1/3), got: {}",
                    extract_out.describe()
                ));
            }
            let (files, dirs) = collect_tree(&dest);
            if !files.is_empty() || !dirs.is_empty() {
                errors.push(format!(
                    "[{id}] extract with wrong password wrote output: files={:?} dirs={:?}",
                    files.keys().collect::<Vec<_>>(),
                    dirs
                ));
            }
        }
        "reject-corrupt" => {
            let code = extract_out.status.unwrap_or(-1);
            let text = combined(&extract_out);
            if !matches!(code, 1 | 3) || !text.contains("E_CORRUPT_ARCHIVE") {
                errors.push(format!(
                    "[{id}] extract expected corrupt rejection (exit 1/3 + E_CORRUPT_ARCHIVE), got: {}",
                    extract_out.describe()
                ));
            }
        }
        other => errors.push(format!("[{id}] unknown extract spec {other:?}")),
    }
}

// ---------------------------------------------------------------------------
// Default test: manifest + committed binary integrity (no CLI needed).
// ---------------------------------------------------------------------------

#[test]
fn external_fixture_manifest_is_consistent() {
    let manifest = load_manifest();
    assert_eq!(
        manifest.get("schema").and_then(Value::as_u64),
        Some(1),
        "manifest schema"
    );
    let default_password = str_field(&manifest, "password");
    assert_eq!(default_password, "secret123", "fixture password");
    let passwords = manifest.get("passwords").expect("passwords object");
    assert_eq!(
        str_field(passwords, "default"),
        default_password,
        "default password mirror"
    );
    let unicode_password = str_field(passwords, "unicode");
    let alt_password = str_field(passwords, "alt");
    assert!(!unicode_password.is_empty(), "unicode password must be set");
    assert_ne!(
        unicode_password, default_password,
        "unicode password must differ from default"
    );
    assert!(!alt_password.is_empty(), "alt password must be set");
    assert_ne!(
        alt_password, default_password,
        "alt password must differ from default"
    );
    assert_ne!(
        alt_password, unicode_password,
        "alt password must differ from unicode"
    );
    let source = manifest.get("source").expect("source object");
    let source_files = source
        .get("files")
        .and_then(Value::as_array)
        .expect("source files");
    let source_dirs = source
        .get("dirs")
        .and_then(Value::as_array)
        .expect("source dirs");
    assert_eq!(source_files.len(), 6, "compact source has 6 files");
    assert_eq!(source_dirs.len(), 4, "compact source has 4 directories");
    for f in source_files {
        let p = str_field(f, "path");
        assert!(is_safe_rel(p), "unsafe source path {p:?}");
        let fnv = str_field(f, "fnv1a64");
        assert_eq!(fnv.len(), 16, "fnv1a64 hex length for {p}");
        assert!(
            fnv.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        let sha = str_field(f, "sha256");
        assert_eq!(sha.len(), 64, "sha256 length for {p}");
    }
    // Unicode name, empty file, nested file and empty dir are all represented.
    let source_paths: BTreeSet<&str> = source_files.iter().map(|f| str_field(f, "path")).collect();
    assert!(source_paths.contains("hello.txt"));
    assert!(source_paths.contains("empty.txt"));
    assert!(source_paths.contains("nested/a/b/deep.txt"));
    assert!(source_paths.contains("unicode-你好-世界-日本語-Ελληνικά.txt"));
    let source_dir_names: BTreeSet<&str> =
        source_dirs.iter().map(|d| d.as_str().unwrap()).collect();
    assert!(source_dir_names.contains("empty-dir"));
    assert!(source_dir_names.contains("nested/a/b"));

    let archives = manifest
        .get("archives")
        .and_then(Value::as_array)
        .expect("archives array");
    assert_eq!(
        archives.len(),
        EXPECTED_PLAIN + EXPECTED_ENCRYPTED + EXPECTED_TRUNCATED,
        "archive count"
    );
    let mut ids = BTreeSet::new();
    let mut paths = BTreeSet::new();
    let mut plain_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut kind_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut encrypted_producers = BTreeSet::new();
    let mut encrypted_formats = BTreeSet::new();
    let by_path: BTreeMap<String, &Value> = archives
        .iter()
        .map(|a| (str_field(a, "path").to_string(), a))
        .collect();

    for a in archives {
        let id = str_field(a, "id");
        let rel = str_field(a, "path");
        let producer = str_field(a, "producer");
        let format = str_field(a, "format");
        let kind = str_field(a, "kind");
        assert!(ids.insert(id.to_string()), "duplicate id {id}");
        assert!(paths.insert(rel.to_string()), "duplicate path {rel}");
        assert!(is_safe_rel(rel), "unsafe fixture path {rel:?}");
        assert!(
            matches!(producer, "bandizip" | "7zip" | "tuckvyn"),
            "{id}: producer {producer:?}"
        );
        assert!(
            matches!(
                format,
                "zip-store"
                    | "zip-deflate"
                    | "7z-lzma2"
                    | "tar"
                    | "tar-gz"
                    | "gz"
                    | "7z AES-256"
                    | "7z-lzma2 AES-256"
                    | "7z-lzma2 AES-256 + header"
                    | "7z AES-256 (Unicode)"
                    | "7z-lzma2 AES-256 (Unicode)"
                    | "7z-lzma2 AES-256 + header (Unicode)"
                    | "7z AES-256 (Store)"
                    | "ZIP AES-256"
                    | "ZIP ZipCrypto"
            ),
            "{id}: format {format:?}"
        );
        assert!(
            matches!(kind, "plain" | "encrypted" | "truncated"),
            "{id}: kind {kind:?}"
        );
        *kind_counts.entry(kind.to_string()).or_default() += 1;
        let full = fixtures_dir().join(rel);
        let bytes =
            fs::read(&full).unwrap_or_else(|e| panic!("{id}: cannot read {}: {e}", full.display()));
        assert!(
            (bytes.len() as u64) < MAX_FIXTURE_BYTES,
            "{id}: fixture is {} bytes (>= 2 MiB)",
            bytes.len()
        );
        assert_eq!(
            a.get("size").and_then(Value::as_u64),
            Some(bytes.len() as u64),
            "{id}: manifest size mismatch"
        );
        assert!(
            str_field(a, "sha256").eq_ignore_ascii_case(&sha256_hex(&bytes)),
            "{id}: sha256 mismatch"
        );
        let spec = a
            .get("tuckvyn")
            .unwrap_or_else(|| panic!("{id}: missing tuckvyn spec"));
        let list = str_field(spec, "list");
        let extract = str_field(spec, "extract");
        let test = str_field(spec, "test");
        let list_ok = ["pass", "wrong-password", "reject-corrupt", "tolerant"];
        let op_ok = [
            "pass",
            "wrong-password",
            "known-name-skip",
            "reject-corrupt",
        ];
        assert!(list_ok.contains(&list), "{id}: bad list spec {list:?}");
        assert!(
            op_ok.contains(&extract),
            "{id}: bad extract spec {extract:?}"
        );
        assert!(op_ok.contains(&test), "{id}: bad test spec {test:?}");
        let expected_files = a
            .get("expected_files")
            .and_then(Value::as_array)
            .expect("expected_files");
        let expected_dirs = a
            .get("expected_dirs")
            .and_then(Value::as_array)
            .expect("expected_dirs");
        for f in expected_files {
            let p = str_field(f, "path");
            assert!(is_safe_rel(p), "{id}: unsafe expected file {p:?}");
            assert!(
                f.get("size").and_then(Value::as_u64).is_some(),
                "{id}: size for {p}"
            );
            let fnv = str_field(f, "fnv1a64");
            assert_eq!(fnv.len(), 16, "{id}: fnv1a64 length for {p}");
            assert_eq!(
                str_field(f, "sha256").len(),
                64,
                "{id}: sha256 length for {p}"
            );
        }
        for d in expected_dirs {
            let p = d.as_str().unwrap_or_else(|| panic!("{id}: non-string dir"));
            assert!(is_safe_rel(p), "{id}: unsafe expected dir {p:?}");
        }
        match kind {
            "plain" => {
                *plain_counts.entry(producer.to_string()).or_default() += 1;
                assert_eq!(
                    a.get("password").and_then(Value::as_str),
                    None,
                    "{id}: plain has password"
                );
                assert_eq!(a.get("truncated_percent").and_then(Value::as_u64), Some(0));
                assert!(!expected_files.is_empty(), "{id}: plain expected files");
                let ext = archive_ext(format);
                assert!(
                    rel.ends_with(ext),
                    "{id}: plain path {rel} does not end with {ext}"
                );
                assert_eq!(list, "pass", "{id}: plain list spec");
                assert_eq!(test, "pass", "{id}: plain test spec");
                if producer == "bandizip" && (format == "tar" || format == "tar-gz") {
                    assert_eq!(
                        opt_str(spec, "list_names"),
                        Some("content-only"),
                        "{id}: known-name list"
                    );
                    assert_eq!(extract, "known-name-skip", "{id}: known-name extract");
                } else {
                    assert_eq!(
                        opt_str(spec, "list_names"),
                        Some("exact"),
                        "{id}: list_names"
                    );
                    assert_eq!(extract, "pass", "{id}: plain extract spec");
                }
            }
            "encrypted" => {
                encrypted_producers.insert(producer.to_string());
                encrypted_formats.insert(format.to_string());
                // Task-34: 7z AES-256 now round-trips with 7-Zip/Bandizip, including
                // Unicode passphrases and stored (uncompressed) entries. Each entry
                // declares the passphrase its producer/consumer must use.
                let expected_password = if format.ends_with("(Unicode)") {
                    unicode_password
                } else if format.ends_with("(Store)") {
                    alt_password
                } else {
                    default_password
                };
                assert_eq!(
                    a.get("password").and_then(Value::as_str),
                    Some(expected_password),
                    "{id}: encrypted password"
                );
                assert_eq!(a.get("truncated_percent").and_then(Value::as_u64), Some(0));
                assert!(!expected_files.is_empty(), "{id}: encrypted expected files");
                assert_eq!(
                    rel.split('/').next(),
                    Some("encrypted"),
                    "{id}: encrypted path"
                );
                let expected_ext = match format {
                    "7z AES-256"
                    | "7z-lzma2 AES-256"
                    | "7z-lzma2 AES-256 + header"
                    | "7z AES-256 (Unicode)"
                    | "7z-lzma2 AES-256 (Unicode)"
                    | "7z-lzma2 AES-256 + header (Unicode)"
                    | "7z AES-256 (Store)" => ".7z",
                    "ZIP AES-256" | "ZIP ZipCrypto" => ".zip",
                    other => panic!("{id}: unknown encrypted format {other}"),
                };
                assert!(rel.ends_with(expected_ext), "{id}: encrypted extension");
                if format.contains("7z") && format.contains("AES") {
                    let expected_method = if format.contains("Store") {
                        "store"
                    } else {
                        "lzma2"
                    };
                    assert_eq!(
                        opt_str(a, "method"),
                        Some(expected_method),
                        "{id}: 7z AES method"
                    );
                } else {
                    assert_eq!(
                        a.get("method").and_then(Value::as_str),
                        None,
                        "{id}: non-7z AES method"
                    );
                }
                // After task-34 every encrypted fixture (7z AES-256, ZIP AES-256,
                // ZIP ZipCrypto, ASCII/Unicode/Store, visible/encrypted header) must
                // list, extract and test cleanly with its declared password.
                assert_eq!(list, "pass", "{id}: encrypted list");
                assert_eq!(extract, "pass", "{id}: encrypted extract");
                assert_eq!(test, "pass", "{id}: encrypted test");
                assert_eq!(
                    opt_str(spec, "list_names"),
                    Some("exact"),
                    "{id}: list_names"
                );
            }
            "truncated" => {
                assert_eq!(
                    a.get("password").and_then(Value::as_str),
                    None,
                    "{id}: truncated password"
                );
                assert_eq!(a.get("truncated_percent").and_then(Value::as_u64), Some(10));
                assert!(expected_files.is_empty(), "{id}: truncated expected files");
                assert!(expected_dirs.is_empty(), "{id}: truncated expected dirs");
                assert_eq!(extract, "reject-corrupt", "{id}: truncated extract");
                assert_eq!(test, "reject-corrupt", "{id}: truncated test");
                assert_eq!(
                    rel.split('/').next(),
                    Some("truncated"),
                    "{id}: truncated path"
                );
                let plain_rel = format!(
                    "plain/{producer}/{producer}-{format}{}",
                    archive_ext(format)
                );
                by_path
                    .get(&plain_rel)
                    .unwrap_or_else(|| panic!("{id}: missing plain counterpart {plain_rel}"));
                let plain_bytes =
                    fs::read(fixtures_dir().join(&plain_rel)).expect("read plain counterpart");
                let keep = ((plain_bytes.len() as f64) * 0.9).floor() as usize;
                assert_eq!(
                    bytes.len(),
                    keep,
                    "{id}: truncated length is not floor(90%)"
                );
                assert!(
                    bytes.as_slice() == &plain_bytes[..keep],
                    "{id}: truncated bytes are not a 90% prefix"
                );
                let expect_list = if format == "tar" || format == "gz" {
                    "tolerant"
                } else {
                    "reject-corrupt"
                };
                assert_eq!(list, expect_list, "{id}: truncated list spec");
            }
            _ => unreachable!(),
        }
    }
    assert_eq!(kind_counts.get("plain"), Some(&EXPECTED_PLAIN));
    assert_eq!(kind_counts.get("encrypted"), Some(&EXPECTED_ENCRYPTED));
    assert_eq!(kind_counts.get("truncated"), Some(&EXPECTED_TRUNCATED));
    for producer in ["bandizip", "7zip", "tuckvyn"] {
        assert_eq!(
            plain_counts.get(producer),
            Some(&6),
            "plain fixtures for {producer}"
        );
    }
    assert_eq!(encrypted_producers.len(), 3, "encrypted producers");
    for producer in ["bandizip", "7zip", "tuckvyn"] {
        assert!(
            encrypted_producers.contains(producer),
            "encrypted fixtures for {producer}"
        );
    }
    for format in [
        "7z AES-256",
        "7z-lzma2 AES-256",
        "7z-lzma2 AES-256 + header",
        "7z AES-256 (Unicode)",
        "7z-lzma2 AES-256 (Unicode)",
        "7z-lzma2 AES-256 + header (Unicode)",
        "7z AES-256 (Store)",
        "ZIP AES-256",
        "ZIP ZipCrypto",
    ] {
        assert!(
            encrypted_formats.contains(format),
            "encrypted fixture format {format}"
        );
    }

    // task-34: Store + AES-256 wrong-password negative checks. Two producers
    // (7-Zip and Tuckvyn) x two operations (test and extract).
    let negative = manifest
        .get("negative_checks")
        .and_then(Value::as_array)
        .expect("negative_checks array");
    assert_eq!(negative.len(), 4, "negative check count");
    let mut negative_ids = BTreeSet::new();
    let mut negative_archives = BTreeSet::new();
    for n in negative {
        let id = str_field(n, "id");
        assert!(
            negative_ids.insert(id.to_string()),
            "duplicate negative id {id}"
        );
        let archive = str_field(n, "archive");
        negative_archives.insert(archive.to_string());
        let a = by_path
            .get(archive)
            .unwrap_or_else(|| panic!("{id}: unknown archive {archive}"));
        assert_eq!(
            a.get("method").and_then(Value::as_str),
            Some("store"),
            "{id}: negative check must target a Store 7z archive"
        );
        let op = str_field(n, "operation");
        assert!(
            matches!(op, "test" | "extract"),
            "{id}: negative operation {op:?}"
        );
        assert_eq!(
            str_field(n, "expected_code"),
            "E_WRONG_PASSWORD",
            "{id}: expected code"
        );
        assert!(
            opt_str(n, "password").is_some_and(|p| !p.is_empty()),
            "{id}: negative password"
        );
        if op == "extract" {
            assert_eq!(
                n.get("expect_no_files").and_then(Value::as_bool),
                Some(true),
                "{id}: extract negative must expect no output"
            );
        }
    }
    for archive in [
        "encrypted/7zip-7z-aes-store-altpass.7z",
        "encrypted/tuckvyn-7z-aes-store-altpass.7z",
    ] {
        assert!(
            negative_archives.contains(archive),
            "missing Store wrong-password negative rows for {archive}"
        );
    }
    assert_eq!(encrypted_formats.len(), 9, "distinct encrypted formats");
}

/// Replays a Store + AES-256 wrong-password negative row. A wrong password on
/// a Store (copied, not compressed) encrypted stream is indistinguishable from
/// tampered ciphertext; task-34 maps both to E_WRONG_PASSWORD (7-Zip reports
/// "Wrong password?" for both). Extraction must not leave any output behind.
fn check_negative_check(n: &Value, errors: &mut Vec<String>) {
    let id = str_field(n, "id");
    let rel = str_field(n, "archive");
    let archive = fixtures_dir().join(rel);
    let archive_s = archive.to_string_lossy().into_owned();
    let password = opt_str(n, "password").unwrap_or("");
    let expected_code = str_field(n, "expected_code");
    let password_arg = format!("--password={password}");
    match str_field(n, "operation") {
        "test" => {
            let args = ["test", archive_s.as_str(), "--json", password_arg.as_str()];
            let out = run_cli(&args, None);
            assert_no_panic(&format!("{id}/test"), &out, errors);
            let code = out.status.unwrap_or(-1);
            let text = combined(&out);
            if !matches!(code, 1 | 3) || !text.contains(expected_code) {
                errors.push(format!(
                    "[{id}] test expected wrong-password rejection (exit 1/3 + {expected_code}), got: {}",
                    out.describe()
                ));
            }
        }
        "extract" => {
            let tmp = tempfile::tempdir().expect("tempdir for negative extract");
            let dest = tmp.path().join("out");
            fs::create_dir_all(&dest).expect("create negative extract dest");
            let dest_s = dest.to_string_lossy().into_owned();
            let args = [
                "extract",
                archive_s.as_str(),
                "-C",
                dest_s.as_str(),
                "--json",
                password_arg.as_str(),
            ];
            let out = run_cli(&args, None);
            assert_no_panic(&format!("{id}/extract"), &out, errors);
            let code = out.status.unwrap_or(-1);
            let text = combined(&out);
            if !matches!(code, 1 | 3) || !text.contains(expected_code) {
                errors.push(format!(
                    "[{id}] extract expected wrong-password rejection (exit 1/3 + {expected_code}), got: {}",
                    out.describe()
                ));
            }
            let (files, dirs) = collect_tree(&dest);
            if !files.is_empty() || !dirs.is_empty() {
                errors.push(format!(
                    "[{id}] wrong-password extract wrote output: files={:?} dirs={:?}",
                    files.keys().collect::<Vec<_>>(),
                    dirs
                ));
            }
        }
        other => errors.push(format!("[{id}] unknown negative operation {other:?}")),
    }
}
// ---------------------------------------------------------------------------
// Ignored test: replay every fixture against the Tuckvyn CLI.
// ---------------------------------------------------------------------------

#[test]
#[ignore = "needs a built Tuckvyn CLI; run via scripts/interop-external.ps1 -RunRustTest"]
fn external_fixture_matrix_matches_documented_behaviour() {
    let manifest = load_manifest();
    let default_password = str_field(&manifest, "password").to_string();
    let archives = manifest
        .get("archives")
        .and_then(Value::as_array)
        .expect("archives");
    let mut errors = Vec::new();
    for a in archives {
        let id = str_field(a, "id").to_string();
        // A panic inside one archive's check must not hide the rest; catch it
        // and report it as a failure for that fixture.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            check_archive(a, &default_password, &mut errors)
        }));
        if let Err(payload) = result {
            let msg = payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                .unwrap_or_else(|| "non-string panic".to_string());
            errors.push(format!("[{id}] test helper panicked: {msg}"));
        }
    }
    if let Some(negative) = manifest.get("negative_checks").and_then(Value::as_array) {
        for n in negative {
            let id = str_field(n, "id").to_string();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                check_negative_check(n, &mut errors)
            }));
            if let Err(payload) = result {
                let msg = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                    .unwrap_or_else(|| "non-string panic".to_string());
                errors.push(format!("[{id}] negative check helper panicked: {msg}"));
            }
        }
    }
    assert!(
        errors.is_empty(),
        "external fixture matrix mismatches ({}):\n{}",
        errors.len(),
        errors.join("\n")
    );
}
