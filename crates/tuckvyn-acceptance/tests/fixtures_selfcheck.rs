//! Self-checks for the fixture writers. These do not touch the product at all:
//! they prove the CRC implementation, the ZIP layout and the ZipCrypto fixture
//! are correct (the latter cross-checked with Python's `zipfile`), so any
//! failure in the hostile/legacy tests is attributable to the reader under
//! test, not to a broken fixture.

mod common;

use std::process::Command;

use common::zipgen::*;

#[test]
fn crc32_known_vectors() {
    assert_eq!(crc32(b""), 0);
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(crc32(b"hello"), 0x3610_A686);
}

#[test]
fn simple_zip_has_expected_structure() {
    let zip = simple_zip(&[("a.txt", b"hello"), ("dir/b.bin", &[1, 2, 3])]);
    let eocd = zip.len() - 22;
    assert_eq!(&zip[eocd..eocd + 4], b"PK\x05\x06");
    let entries = u16::from_le_bytes([zip[eocd + 10], zip[eocd + 11]]);
    assert_eq!(entries, 2);
    assert_eq!(&zip[0..4], b"PK\x03\x04");
    let cd_off = u32::from_le_bytes(zip[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
    assert_eq!(&zip[cd_off..cd_off + 4], b"PK\x01\x02");
}

#[test]
fn symlink_entry_encodes_s_iflnk_mode() {
    let zip = build_zip(&[Entry::symlink("link", b"../../etc/passwd")]);
    let (_, offsets) = build_zip_with_offsets(&[Entry::symlink("link", b"../../etc/passwd")]);
    let data = &zip[offsets[0].data..];
    assert!(data.starts_with(b"../../etc/passwd"));
    // central dir: version made by = UNIX (3), external attrs high word = 0xA1FF
    let cd = find(&zip, b"PK\x01\x02").expect("central header");
    assert_eq!(zip[cd + 5], 3, "version made by high byte must be UNIX");
    let ext = u32::from_le_bytes(zip[cd + 38..cd + 42].try_into().unwrap());
    assert_eq!(ext >> 16, 0o120777);
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn python_available() -> bool {
    Command::new("python")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[test]
fn zipcrypto_fixture_is_readable_by_python_zipfile() {
    if !python_available() {
        eprintln!("SKIP[fixtures]: python not available for the ZipCrypto cross-check");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy.zip");
    let data = b"ZipCrypto legacy fixture payload\n".repeat(8);
    let zip = build_zipcrypto_zip("legacy/secret.txt", &data, "legacy-pass");
    std::fs::write(&path, &zip).unwrap();

    let script = r#"
import sys, zipfile
p, pw, expect_len = sys.argv[1], sys.argv[2], int(sys.argv[3])
z = zipfile.ZipFile(p)
info = z.infolist()[0]
assert info.filename == "legacy/secret.txt", info.filename
assert info.flag_bits & 1, "encrypted flag not set"
data = z.read(info.filename, pwd=pw.encode())
assert len(data) == expect_len, len(data)
assert data.startswith(b"ZipCrypto legacy fixture payload\n")
# wrong password must fail
try:
    z.read(info.filename, pwd=b"nope")
except Exception:
    pass
else:
    raise SystemExit("wrong password unexpectedly decrypted")
print("ok")
"#;
    let out = Command::new("python")
        .arg("-c")
        .arg(script)
        .arg(&path)
        .arg("legacy-pass")
        .arg(data.len().to_string())
        .output()
        .expect("run python");
    assert!(
        out.status.success(),
        "python could not read the ZipCrypto fixture:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn simple_zip_is_readable_by_python_zipfile() {
    if !python_available() {
        eprintln!("SKIP[fixtures]: python not available for the ZIP cross-check");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plain.zip");
    let zip = simple_zip(&[("a.txt", b"hello"), ("dir/b.bin", &[1, 2, 3])]);
    std::fs::write(&path, &zip).unwrap();
    let script = r#"
import sys, zipfile
z = zipfile.ZipFile(sys.argv[1])
assert z.testzip() is None
assert z.read("a.txt") == b"hello"
assert z.read("dir/b.bin") == bytes([1, 2, 3])
print("ok")
"#;
    let out = Command::new("python")
        .arg("-c")
        .arg(script)
        .arg(&path)
        .output()
        .expect("run python");
    assert!(
        out.status.success(),
        "python could not read the fixture ZIP:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
