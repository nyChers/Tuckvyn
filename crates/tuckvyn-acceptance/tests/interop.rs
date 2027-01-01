//! AC-5: external tool interoperability.
//!
//! Two directions for each external tool:
//!   * the tool reads what we wrote (archive created by Tuckvyn, unpacked by the
//!     tool, bytes compared on disk), and
//!   * we read what the tool wrote (archive created by the tool, unpacked by
//!     Tuckvyn, bytes compared on disk).
//!
//! Tools: Python's stdlib `zipfile` / `tarfile` / `gzip` (available as
//! `python`, `python3`, `py` or `TUCKVYN_PYTHON`) and `bsdtar` (`bsdtar`,
//! `tar`, `TUCKVYN_BSDTAR` or the Miniforge copy). A tool that is genuinely
//! absent is reported as `SKIP[interop]: ...`, never as a pass.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::*;
use tuckvyn_app::{ArchiveService, ConflictPolicy};
use tuckvyn_core::FormatId;

struct ToolOutput {
    success: bool,
    stdout: String,
    stderr: String,
}

fn run_tool(program: &Path, args: &[&str]) -> ToolOutput {
    match Command::new(program).args(args).output() {
        Ok(out) => ToolOutput {
            success: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        },
        Err(e) => ToolOutput {
            success: false,
            stdout: String::new(),
            stderr: format!("could not spawn {}: {e}", program.display()),
        },
    }
}

fn probe_python(p: &Path) -> bool {
    let out = run_tool(p, &["--version"]);
    out.success && (out.stdout + &out.stderr).starts_with("Python 3")
}

fn find_python() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("TUCKVYN_PYTHON") {
        let p = PathBuf::from(p);
        if probe_python(&p) {
            return Some(p);
        }
    }
    for name in ["python", "python3", "py"] {
        let p = PathBuf::from(name);
        if probe_python(&p) {
            return Some(p);
        }
    }
    None
}

fn probe_bsdtar(p: &Path) -> bool {
    let out = run_tool(p, &["--version"]);
    out.success && (out.stdout + &out.stderr).contains("bsdtar")
}

fn find_bsdtar() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("TUCKVYN_BSDTAR") {
        let p = PathBuf::from(p);
        if probe_bsdtar(&p) {
            return Some(p);
        }
    }
    let mut candidates = vec![PathBuf::from(r"D:\miniforge3\Library\bin\bsdtar.exe")];
    candidates.push(PathBuf::from("bsdtar"));
    candidates.push(PathBuf::from("tar"));
    for p in candidates {
        if p.exists() || p.components().count() == 1 {
            if probe_bsdtar(&p) {
                return Some(p);
            }
        }
    }
    None
}

fn path_arg(p: &Path) -> &str {
    p.to_str().expect("temp paths are UTF-8")
}

/// Materialise `content` under `<td>/fixture/<label>/` and return
/// (source dir, expected archive-relative map).
fn fixture(
    td: &tempfile::TempDir,
    content: Content,
) -> (PathBuf, std::collections::BTreeMap<String, Vec<u8>>) {
    let label = content.label();
    let fx = content_fixture(content);
    let root = td.path().join("fixture");
    let src = root.join(label);
    write_fixture(&src, &fx);
    let expected = expected_under(&fx, label);
    (src, expected)
}

fn compare_dir(dir: &Path, expected: &std::collections::BTreeMap<String, Vec<u8>>, ctx: &str) {
    let got = collect_files(dir);
    let mut got_norm: std::collections::BTreeMap<String, Vec<u8>> =
        std::collections::BTreeMap::new();
    for (k, v) in got {
        got_norm.insert(k.replace('\\', "/"), v);
    }
    let norm_expected: std::collections::BTreeMap<String, Vec<u8>> = expected
        .iter()
        .map(|(k, v)| (k.replace('\\', "/"), v.clone()))
        .collect();
    assert_eq!(
        got_norm.keys().collect::<Vec<_>>(),
        norm_expected.keys().collect::<Vec<_>>(),
        "[{ctx}] file sets differ"
    );
    for (name, bytes) in &norm_expected {
        assert_eq!(&got_norm[name], bytes, "[{ctx}] bytes differ for {name:?}");
    }
}

/// Write a helper script to `<td>/<name>` and run it with python.
fn run_python_script(python: &Path, td: &tempfile::TempDir, name: &str, body: &str, args: &[&str]) {
    let script = td.path().join(name);
    fs::write(&script, body).expect("write python script");
    let mut full = vec![path_arg(&script)];
    full.extend_from_slice(args);
    let out = run_tool(python, &full);
    assert!(
        out.success,
        "python helper {name} failed (args {args:?}):\nstdout:\n{}\nstderr:\n{}",
        out.stdout, out.stderr
    );
}

const PY_EXTRACT_ZIP: &str = r#"
import sys, zipfile, os
archive, outdir = sys.argv[1], sys.argv[2]
os.makedirs(outdir, exist_ok=True)
with zipfile.ZipFile(archive) as zf:
    bad = zf.testzip()
    if bad is not None:
        sys.stderr.write("testzip reported a bad entry: %r\n" % (bad,))
        sys.exit(3)
    zf.extractall(outdir)
"#;

const PY_EXTRACT_TAR: &str = r#"
import sys, tarfile, os
archive, outdir = sys.argv[1], sys.argv[2]
os.makedirs(outdir, exist_ok=True)
with tarfile.open(archive, "r:*") as tf:
    members = tf.getmembers()
    for m in members:
        if m.isfile():
            f = tf.extractfile(m)
            if f is None:
                sys.stderr.write("no payload for %r\n" % (m.name,))
                sys.exit(3)
            data = f.read()
            target = os.path.join(outdir, m.name)
            os.makedirs(os.path.dirname(target), exist_ok=True)
            with open(target, "wb") as out:
                out.write(data)
"#;

const PY_MAKE_ZIP: &str = r#"
import sys, zipfile, os
archive, srcdir, arcroot = sys.argv[1], sys.argv[2], sys.argv[3]
entries = []
for base, dirs, files in os.walk(srcdir):
    dirs.sort()
    for name in sorted(files):
        full = os.path.join(base, name)
        rel = os.path.relpath(full, srcdir).replace(os.sep, "/")
        entries.append((full, arcroot + "/" + rel))
with zipfile.ZipFile(archive, "w", allowZip64=True) as zf:
    for i, (full, arcname) in enumerate(entries):
        method = zipfile.ZIP_DEFLATED if i % 2 == 0 else zipfile.ZIP_STORED
        zf.write(full, arcname, compress_type=method)
    # An all-ASCII name, a nested directory entry and a UTF-8 name.
    zf.writestr(zipfile.ZipInfo("frompython-empty.txt"), b"")
    info = zipfile.ZipInfo("frompython-unicode-\u4e2d\u6587.txt")
    zf.writestr(info, b"unicode payload\n")
"#;

const PY_MAKE_TAR: &str = r#"
import sys, tarfile, os
archive, srcdir, arcroot, mode = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
with tarfile.open(archive, mode) as tf:
    tf.add(srcdir, arcname=arcroot, recursive=True)
"#;

const PY_READ_GZIP: &str = r#"
import sys, gzip
src, out = sys.argv[1], sys.argv[2]
with gzip.open(src, "rb") as f:
    data = f.read()
with open(out, "wb") as f:
    f.write(data)
"#;

const PY_WRITE_GZIP: &str = r#"
import sys, gzip
src, out = sys.argv[1], sys.argv[2]
with open(src, "rb") as f:
    data = f.read()
with gzip.open(out, "wb", compresslevel=6) as f:
    f.write(data)
"#;

fn zip_or_skip(svc: &ArchiveService, area: &str) -> bool {
    caps_or_skip(area, svc, FormatId::Zip, true).is_some()
}

#[test]
fn python_zipfile_reads_our_zip() {
    let area = "interop/python-zip/read-ours";
    let svc = service();
    if !zip_or_skip(&svc, area) {
        return;
    }
    let Some(python) = find_python() else {
        skip(area, "python 3 not found (set TUCKVYN_PYTHON)");
        return;
    };
    for content in [Content::Nested, Content::UnicodeNames] {
        let td = tempfile::tempdir().expect("tempdir");
        let (src, expected) = fixture(&td, content);
        let archive = td.path().join(format!("ours-{}.zip", content.label()));
        create(&svc, &[src], &archive, FormatId::Zip).expect("create zip");
        let outdir = td.path().join("python-out");
        run_python_script(
            &python,
            &td,
            "extract_zip.py",
            PY_EXTRACT_ZIP,
            &[path_arg(&archive), path_arg(&outdir)],
        );
        compare_dir(&outdir, &expected, &format!("{area}/{}", content.label()));
    }
}

#[test]
fn we_read_python_zipfile_output() {
    let area = "interop/python-zip/read-theirs";
    let svc = service();
    if !zip_or_skip(&svc, area) {
        return;
    }
    let Some(python) = find_python() else {
        skip(area, "python 3 not found (set TUCKVYN_PYTHON)");
        return;
    };
    let td = tempfile::tempdir().expect("tempdir");
    let (src, mut expected) = fixture(&td, Content::Nested);
    // Map the nested fixture under the "frompython/" root, plus the two extra
    // entries the script adds.
    expected = expected
        .into_iter()
        .map(|(k, v)| {
            let rest = k
                .strip_prefix(&format!("{}/", Content::Nested.label()))
                .unwrap_or(&k)
                .to_string();
            (format!("frompython/{rest}"), v)
        })
        .collect();
    expected.insert("frompython-empty.txt".to_string(), Vec::new());
    expected.insert(
        "frompython-unicode-中文.txt".to_string(),
        b"unicode payload\n".to_vec(),
    );

    let archive = td.path().join("theirs.zip");
    run_python_script(
        &python,
        &td,
        "make_zip.py",
        PY_MAKE_ZIP,
        &[path_arg(&archive), path_arg(&src), "frompython"],
    );

    let listed = list(&svc, &archive, None)
        .unwrap_or_else(|e| panic!("[{area}] list failed: {e} ({})", e.code().as_str()));
    let names = entry_names(&listed);
    for required in ["frompython-empty.txt", "frompython-unicode-中文.txt"] {
        assert!(
            names.iter().any(|n| n == required),
            "[{area}] python-written entry {required:?} not listed; got {names:?}"
        );
    }
    let report = test_archive(&svc, &archive, None)
        .unwrap_or_else(|e| panic!("[{area}] test failed: {e} ({})", e.code().as_str()));
    assert!(
        report.ok,
        "[{area}] python-written zip did not verify: {:?}",
        report.failures
    );

    let dest = td.path().join("ours");
    extract(&svc, &archive, &dest, ConflictPolicy::Fail, None)
        .unwrap_or_else(|e| panic!("[{area}] extract failed: {e} ({})", e.code().as_str()));
    compare_dir(&dest, &expected, area);
    assert_no_temp_leftovers(&dest, area);
}

#[test]
fn python_tarfile_reads_our_tar_and_tar_gz() {
    let area = "interop/python-tar/read-ours";
    let svc = service();
    let Some(python) = find_python() else {
        skip(area, "python 3 not found (set TUCKVYN_PYTHON)");
        return;
    };
    for format in [FormatId::Tar, FormatId::TarGz] {
        let area = format!("{area}/{}", format.name());
        if caps_or_skip(&area, &svc, format, true).is_none() {
            continue;
        }
        let td = tempfile::tempdir().expect("tempdir");
        let (src, expected) = fixture(&td, Content::Nested);
        let archive = td
            .path()
            .join(format!("ours.{}", format.name().replace('.', "")));
        create(&svc, &[src], &archive, format).expect("create tar");
        let outdir = td.path().join("python-out");
        run_python_script(
            &python,
            &td,
            "extract_tar.py",
            PY_EXTRACT_TAR,
            &[path_arg(&archive), path_arg(&outdir)],
        );
        compare_dir(&outdir, &expected, &area);
    }
}

#[test]
fn we_read_python_tarfile_output() {
    let area = "interop/python-tar/read-theirs";
    let svc = service();
    let Some(python) = find_python() else {
        skip(area, "python 3 not found (set TUCKVYN_PYTHON)");
        return;
    };
    for format in [FormatId::Tar, FormatId::TarGz] {
        let area_f = format!("{area}/{}", format.name());
        if caps_or_skip(&area_f, &svc, format, true).is_none() {
            continue;
        }
        let td = tempfile::tempdir().expect("tempdir");
        let (src, nested) = fixture(&td, Content::Nested);
        let expected: std::collections::BTreeMap<String, Vec<u8>> = nested
            .into_iter()
            .map(|(k, v)| {
                let rest = k
                    .strip_prefix(&format!("{}/", Content::Nested.label()))
                    .unwrap_or(&k)
                    .to_string();
                (format!("frompython/{rest}"), v)
            })
            .collect();
        let archive = td
            .path()
            .join(format!("theirs.{}", format.name().replace('.', "")));
        let mode = if matches!(format, FormatId::TarGz) {
            "w:gz"
        } else {
            "w"
        };
        run_python_script(
            &python,
            &td,
            "make_tar.py",
            PY_MAKE_TAR,
            &[path_arg(&archive), path_arg(&src), "frompython", mode],
        );

        let report = test_archive(&svc, &archive, None)
            .unwrap_or_else(|e| panic!("[{area_f}] test failed: {e} ({})", e.code().as_str()));
        assert!(
            report.ok,
            "[{area_f}] python-written {} did not verify: {:?}",
            format.name(),
            report.failures
        );
        let dest = td.path().join("ours");
        extract(&svc, &archive, &dest, ConflictPolicy::Fail, None)
            .unwrap_or_else(|e| panic!("[{area_f}] extract failed: {e} ({})", e.code().as_str()));
        compare_dir(&dest, &expected, &area_f);
        assert_no_temp_leftovers(&dest, &area_f);
    }
}

#[test]
fn python_gzip_interop_both_ways() {
    let area = "interop/python-gzip";
    let svc = service();
    let Some(python) = find_python() else {
        skip(area, "python 3 not found (set TUCKVYN_PYTHON)");
        return;
    };
    if caps_or_skip(area, &svc, FormatId::Gz, true).is_none() {
        return;
    }
    let payload = text_payload();
    let td = tempfile::tempdir().expect("tempdir");
    let plain = td.path().join("plain.txt");
    fs::write(&plain, &payload).expect("write plain");

    // ours -> python
    let ours = td.path().join("ours.gz");
    create(&svc, &[plain.clone()], &ours, FormatId::Gz).expect("create gz");
    let out = td.path().join("python-decoded.txt");
    run_python_script(
        &python,
        &td,
        "read_gzip.py",
        PY_READ_GZIP,
        &[path_arg(&ours), path_arg(&out)],
    );
    assert_eq!(
        fs::read(&out).expect("read decoded"),
        payload,
        "[{area}] python could not reproduce our gzip payload"
    );

    // theirs -> us
    let theirs = td.path().join("theirs.gz");
    run_python_script(
        &python,
        &td,
        "write_gzip.py",
        PY_WRITE_GZIP,
        &[path_arg(&plain), path_arg(&theirs)],
    );
    let report = test_archive(&svc, &theirs, None)
        .unwrap_or_else(|e| panic!("[{area}] test failed: {e} ({})", e.code().as_str()));
    assert!(
        report.ok,
        "[{area}] python-written gzip did not verify: {:?}",
        report.failures
    );
    let dest = td.path().join("ours");
    extract(&svc, &theirs, &dest, ConflictPolicy::Fail, None)
        .unwrap_or_else(|e| panic!("[{area}] extract failed: {e} ({})", e.code().as_str()));
    let files = collect_files(&dest);
    assert_eq!(
        files.len(),
        1,
        "[{area}] expected one decoded file, got {:?}",
        files.keys().collect::<Vec<_>>()
    );
    assert_eq!(
        files.values().next().unwrap(),
        &payload,
        "[{area}] python-written gzip decoded wrongly"
    );
    assert_no_temp_leftovers(&dest, area);
}

#[test]
fn bsdtar_reads_our_archives_and_we_read_its() {
    let area = "interop/bsdtar";
    let svc = service();
    let Some(bsdtar) = find_bsdtar() else {
        skip(area, "bsdtar not found (set TUCKVYN_BSDTAR)");
        return;
    };

    // ours -> bsdtar: zip, tar, tar.gz
    for format in [FormatId::Zip, FormatId::Tar, FormatId::TarGz] {
        let area_f = format!("{area}/read-ours/{}", format.name());
        if caps_or_skip(&area_f, &svc, format, true).is_none() {
            continue;
        }
        let td = tempfile::tempdir().expect("tempdir");
        let (src, expected) = fixture(&td, Content::Nested);
        let archive = td
            .path()
            .join(format!("ours.{}", format.name().replace('.', "")));
        create(&svc, &[src], &archive, format).expect("create");
        let listed = run_tool(&bsdtar, &["-tf", path_arg(&archive)]);
        assert!(
            listed.success,
            "[{area_f}] bsdtar -tf failed:\n{}\n{}",
            listed.stdout, listed.stderr
        );
        let outdir = td.path().join("bsdtar-out");
        fs::create_dir_all(&outdir).expect("outdir");
        let extracted = run_tool(
            &bsdtar,
            &["-xf", path_arg(&archive), "-C", path_arg(&outdir)],
        );
        assert!(
            extracted.success,
            "[{area_f}] bsdtar -xf failed:\n{}\n{}",
            extracted.stdout, extracted.stderr
        );
        compare_dir(&outdir, &expected, &area_f);
    }

    // bsdtar -> ours: tar.gz and zip
    for (format, create_args) in [
        (FormatId::TarGz, vec!["-czf"]),
        (FormatId::Zip, vec!["-a", "-cf"]),
    ] {
        let area_f = format!("{area}/read-theirs/{}", format.name());
        if caps_or_skip(&area_f, &svc, format, true).is_none() {
            continue;
        }
        let td = tempfile::tempdir().expect("tempdir");
        let (_src, expected) = fixture(&td, Content::Nested);
        let root = td.path().join("fixture");
        let archive = td
            .path()
            .join(format!("theirs.{}", format.name().replace('.', "")));
        let mut args = create_args.clone();
        args.push(path_arg(&archive));
        args.push("-C");
        args.push(path_arg(&root));
        args.push(Content::Nested.label());
        let made = run_tool(&bsdtar, &args);
        assert!(
            made.success,
            "[{area_f}] bsdtar create failed:\n{}\n{}",
            made.stdout, made.stderr
        );

        let report = test_archive(&svc, &archive, None)
            .unwrap_or_else(|e| panic!("[{area_f}] test failed: {e} ({})", e.code().as_str()));
        assert!(
            report.ok,
            "[{area_f}] bsdtar-written {} did not verify: {:?}",
            format.name(),
            report.failures
        );
        let dest = td.path().join("ours");
        extract(&svc, &archive, &dest, ConflictPolicy::Fail, None)
            .unwrap_or_else(|e| panic!("[{area_f}] extract failed: {e} ({})", e.code().as_str()));
        compare_dir(&dest, &expected, &area_f);
        assert_no_temp_leftovers(&dest, &area_f);
    }
}
