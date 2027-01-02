//! End-to-end CLI checks for read-only LZ4 frame support: `formats`, `list`,
//! `browse`, `info`, `test`, `extract` and `cat` must all work on `.lz4`
//! samples produced by the reference `lz4` CLI, and creating `.lz4` archives
//! must be refused with `E_UNSUPPORTED_FEATURE`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn tuckvyn(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tuckvyn"))
        .args(args)
        .env("TUCKVYN_PLUGIN_CONFIG_DIR", root)
        .env("TUCKVYN_PLUGINS_DIR", root.join("plugins"))
        .env("TUCKVYN_BUILTIN_PLUGINS_DIRS", root.join("bundled"))
        .output()
        .expect("run tuckvyn")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("format")
        .join("tuckvyn-format-stream")
        .join("tests")
        .join("fixtures")
        .join("lz4")
}

fn fixture(name: &str) -> String {
    fixtures().join(name).to_string_lossy().into_owned()
}

#[test]
fn lz4_is_registered_in_the_format_table_as_read_only() {
    let dir = tempfile::tempdir().unwrap();
    let out = tuckvyn(dir.path(), &["formats"]);
    assert!(out.status.success(), "formats failed: {}", stderr(&out));
    let text = stdout(&out);
    let row = text
        .lines()
        .find(|line| line.split_whitespace().next() == Some("lz4"))
        .unwrap_or_else(|| panic!("no lz4 row in `formats`:\n{text}"));
    let cols: Vec<&str> = row.split_whitespace().collect();
    // id | display | read | write | read methods | write methods | aes write
    assert_eq!(cols[0], "lz4");
    assert_eq!(cols[1], "LZ4");
    assert_eq!(cols[2], "yes", "lz4 must be readable: {row}");
    assert_eq!(cols[3], "no", "lz4 writing is out of scope: {row}");
    assert_eq!(cols[4], "lz4", "read method: {row}");
    assert_eq!(cols[5], "-", "no write method: {row}");
    assert_eq!(cols[6], "no", "no AES write support: {row}");
}

#[test]
fn list_browse_info_test_extract_and_cat_work_on_lz4_frames() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let expected_text = fs::read(fixtures().join("text.txt")).unwrap();
    let expected_mixed = fs::read(fixtures().join("mixed.bin")).unwrap();
    let expected_random = fs::read(fixtures().join("random.bin")).unwrap();

    // `formats` in both variants is exercised above; here the read commands.
    for (archive, entry, plain, payload) in [
        ("text.txt.lz4", "text.txt", "text.txt", &expected_text),
        (
            "mixed-b4-bx-bd.lz4",
            "mixed-b4-bx-bd",
            "mixed.bin",
            &expected_mixed,
        ),
        (
            "random.bin.lz4",
            "random.bin",
            "random.bin",
            &expected_random,
        ),
    ] {
        let lz4 = fixture(archive);

        // list
        let out = tuckvyn(root, &["list", &lz4]);
        assert!(
            out.status.success(),
            "list {archive} failed: {}",
            stderr(&out)
        );
        let text = stdout(&out);
        let row = text
            .lines()
            .find(|line| line.contains(entry))
            .unwrap_or_else(|| panic!("`list {archive}` lacks entry {entry}:\n{text}"));
        let cols: Vec<&str> = row.split_whitespace().collect();
        assert_eq!(cols[0], "0", "{archive}: entry id");
        assert_eq!(cols[1], entry, "{archive}: entry name");
        assert_eq!(
            cols[2], "-",
            "{archive}: uncompressed size is unknown up front"
        );
        assert_eq!(cols[3], "lz4", "{archive}: method");
        assert_eq!(cols[4], "file", "{archive}: kind");

        // browse
        let out = tuckvyn(root, &["browse", &lz4]);
        assert!(
            out.status.success(),
            "browse {archive} failed: {}",
            stderr(&out)
        );
        let text = stdout(&out);
        let row = text
            .lines()
            .find(|line| line.ends_with(entry))
            .unwrap_or_else(|| panic!("`browse {archive}` lacks {entry}:\n{text}"));
        let cols: Vec<&str> = row.split_whitespace().collect();
        assert_eq!(cols[0], "file", "{archive}: browse type");
        assert_eq!(cols[1], "-", "{archive}: browse size unknown");

        // info
        let out = tuckvyn(root, &["info", &lz4]);
        assert!(
            out.status.success(),
            "info {archive} failed: {}",
            stderr(&out)
        );
        let text = stdout(&out);
        assert!(
            text.contains("Format: lz4 (LZ4)"),
            "info {archive}:\n{text}"
        );
        assert!(text.contains("Entries: 1"), "info {archive}:\n{text}");
        assert!(
            text.contains(&format!(
                "Compressed size: {}",
                fs::metadata(fixtures().join(archive)).unwrap().len()
            )),
            "info {archive}:\n{text}"
        );

        // test
        let out = tuckvyn(root, &["test", &lz4]);
        assert!(
            out.status.success(),
            "test {archive} failed: {}",
            stderr(&out)
        );
        let combined = stdout(&out);
        assert!(
            combined.contains("Result: OK"),
            "test {archive}:\n{combined}"
        );
        assert!(
            combined.contains(&format!("Bytes verified: {}", payload.len())),
            "test {archive}:\n{combined}"
        );

        // extract
        let out_dir = root.join(format!("out-{entry}"));
        let out = tuckvyn(root, &["extract", &lz4, "-C", &out_dir.to_string_lossy()]);
        assert!(
            out.status.success(),
            "extract {archive} failed: {}",
            stderr(&out)
        );
        let extracted = fs::read(out_dir.join(entry)).unwrap_or_else(|e| {
            panic!(
                "extract {archive}: missing {}: {e}",
                out_dir.join(entry).display()
            )
        });
        assert!(extracted == *payload, "extract {archive}: payload differs");

        // cat -o <file>
        let cat_out = root.join(format!("cat-{entry}"));
        let out = tuckvyn(
            root,
            &["cat", &lz4, entry, "-o", &cat_out.to_string_lossy()],
        );
        assert!(
            out.status.success(),
            "cat {archive} failed: {}",
            stderr(&out)
        );
        assert!(
            fs::read(&cat_out).unwrap() == *payload,
            "cat {archive}: payload differs"
        );

        // cat -o - (raw bytes to stdout)
        let out = tuckvyn(root, &["cat", &lz4, entry, "-o", "-"]);
        assert!(out.status.success(), "cat - failed: {}", stderr(&out));
        assert!(
            out.stdout == *payload,
            "cat stdout {archive}: payload differs"
        );

        // The extracted plaintext matches the reference sample that lz4 compressed.
        assert!(
            payload.as_slice() == fs::read(fixtures().join(plain)).unwrap().as_slice(),
            "{archive}: fixture sanity"
        );
    }

    // Empty input: a valid frame that extracts to an empty file.
    let empty_lz4 = fixture("empty.bin.lz4");
    let out = tuckvyn(root, &["test", &empty_lz4]);
    assert!(out.status.success(), "test empty failed: {}", stderr(&out));
    let empty_out = root.join("empty-out");
    let out = tuckvyn(
        root,
        &["extract", &empty_lz4, "-C", &empty_out.to_string_lossy()],
    );
    assert!(
        out.status.success(),
        "extract empty failed: {}",
        stderr(&out)
    );
    assert_eq!(
        fs::read(empty_out.join("empty.bin")).unwrap(),
        Vec::<u8>::new()
    );

    // Concatenated reference-CLI frames (as `cat a.lz4 b.lz4` produces).
    let mut joined = fs::read(fixtures().join("text.txt.lz4")).unwrap();
    joined.extend(fs::read(fixtures().join("mixed-b4-bx-bd.lz4")).unwrap());
    let joined_path = root.join("joined.lz4");
    fs::write(&joined_path, &joined).unwrap();
    let cat_out = root.join("joined.out");
    let out = tuckvyn(
        root,
        &[
            "cat",
            &joined_path.to_string_lossy(),
            "joined",
            "-o",
            &cat_out.to_string_lossy(),
        ],
    );
    assert!(out.status.success(), "cat joined failed: {}", stderr(&out));
    let joined_bytes = fs::read(&cat_out).unwrap();
    assert!(joined_bytes == [expected_text.clone(), expected_mixed.clone()].concat());
}

#[test]
fn corrupt_and_legacy_lz4_samples_report_stable_error_codes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let data = fs::read(fixtures().join("text.txt.lz4")).unwrap();

    // Truncated after a complete header: list may show the entry (the header
    // is valid), but `test` and `extract` must fail with E_CORRUPT_ARCHIVE.
    let cut = root.join("cut.lz4");
    fs::write(&cut, &data[..40]).unwrap();
    let out = tuckvyn(root, &["test", &cut.to_string_lossy()]);
    assert!(!out.status.success(), "test accepted a truncated frame");
    assert!(
        stderr(&out).contains("E_CORRUPT_ARCHIVE"),
        "test truncated: {}",
        stderr(&out)
    );
    let out_dir = root.join("cut-out");
    let out = tuckvyn(
        root,
        &[
            "extract",
            &cut.to_string_lossy(),
            "-C",
            &out_dir.to_string_lossy(),
        ],
    );
    assert!(!out.status.success(), "extract accepted a truncated frame");
    assert!(
        stderr(&out).contains("E_CORRUPT_"),
        "extract truncated: {}",
        stderr(&out)
    );

    // Flipped content-checksum byte: `test` fails with a corruption code.
    let mut flipped = data.clone();
    let last = flipped.len() - 1;
    flipped[last] ^= 0xFF;
    let flip = root.join("flipped.lz4");
    fs::write(&flip, &flipped).unwrap();
    let out = tuckvyn(root, &["test", &flip.to_string_lossy()]);
    assert!(!out.status.success(), "test accepted a corrupted frame");
    assert!(
        stderr(&out).contains("E_CORRUPT_ARCHIVE"),
        "test flipped: {}",
        stderr(&out)
    );

    // Corrupted header magic: list/info fail immediately with E_CORRUPT_ARCHIVE.
    let mut bad_magic = data.clone();
    bad_magic[0] = 0;
    let bad = root.join("bad-magic.lz4");
    fs::write(&bad, &bad_magic).unwrap();
    for cmd in ["list", "info"] {
        let out = tuckvyn(root, &[cmd, &bad.to_string_lossy()]);
        assert!(!out.status.success(), "{cmd} accepted bad magic");
        assert!(
            stderr(&out).contains("E_CORRUPT_ARCHIVE"),
            "{cmd} bad magic: {}",
            stderr(&out)
        );
    }

    // Obsolete legacy frame: rejected as unsupported, not corrupt.
    let legacy = fixture("text-legacy.lz4");
    let out = tuckvyn(root, &["info", &legacy]);
    assert!(!out.status.success(), "info accepted a legacy frame");
    assert!(
        stderr(&out).contains("E_UNSUPPORTED_FEATURE"),
        "legacy info: {}",
        stderr(&out)
    );
    let out = tuckvyn(root, &["test", &legacy]);
    assert!(!out.status.success(), "test accepted a legacy frame");
    assert!(
        stderr(&out).contains("E_UNSUPPORTED_FEATURE"),
        "legacy test: {}",
        stderr(&out)
    );

    // Creating .lz4 archives is out of scope: refused, nothing written.
    let new_archive = root.join("new.lz4");
    let out = tuckvyn(
        root,
        &[
            "create",
            "--output",
            &new_archive.to_string_lossy(),
            &fixture("text.txt"),
        ],
    );
    assert!(!out.status.success(), "create .lz4 must be refused");
    assert!(
        stderr(&out).contains("E_UNSUPPORTED_FEATURE"),
        "create lz4: {}",
        stderr(&out)
    );
    assert!(
        !new_archive.exists(),
        "create must not leave an archive behind"
    );
}
