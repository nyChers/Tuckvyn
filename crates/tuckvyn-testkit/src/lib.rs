//! Tuckvyn testkit: temporary directories, fixture files and tree snapshots
//! shared by unit, integration and acceptance tests.
//!
//! Everything here is plain `std` and has no dependency on the format or codec
//! layers, so it is safe to use from any test target.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A uniquely named temporary directory removed (best effort) when dropped.
#[derive(Debug)]
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// Create a uniquely named directory under the system temp directory.
    pub fn new(prefix: &str) -> io::Result<Self> {
        let base = std::env::temp_dir();
        for _ in 0..64 {
            let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let name = format!("{prefix}-{}-{nanos}-{counter}", std::process::id());
            let path = base.join(name);
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not create a unique temporary directory",
        ))
    }

    /// Root path of the temporary directory.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Join a relative path onto the temporary directory.
    pub fn child(&self, rel: impl AsRef<Path>) -> PathBuf {
        self.path.join(rel)
    }

    /// Create and return the `work` subdirectory (inputs, archives, outputs).
    pub fn work(&self) -> io::Result<PathBuf> {
        let path = self.path.join("work");
        fs::create_dir_all(&path)?;
        Ok(path)
    }

    /// Create (or reuse) a subdirectory and return its path.
    pub fn subdir(&self, rel: impl AsRef<Path>) -> io::Result<PathBuf> {
        let path = self.child(rel);
        fs::create_dir_all(&path)?;
        Ok(path)
    }

    /// Write a file inside the temporary directory, creating parents.
    pub fn write_file(
        &self,
        rel: impl AsRef<Path>,
        bytes: impl AsRef<[u8]>,
    ) -> io::Result<PathBuf> {
        let target = self.child(rel);
        write_file(&target, bytes)?;
        Ok(target)
    }

    /// Read a file inside the temporary directory.
    pub fn read_file(&self, rel: impl AsRef<Path>) -> io::Result<Vec<u8>> {
        read_file(&self.child(rel))
    }

    /// Whether a path exists inside the temporary directory.
    pub fn exists(&self, rel: impl AsRef<Path>) -> bool {
        self.child(rel).exists()
    }

    /// Remove the directory eagerly; dropping afterwards is a no-op.
    pub fn close(self) -> io::Result<()> {
        fs::remove_dir_all(&self.path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Convenience constructor equivalent to [`TempDir::new`].
pub fn temp_dir(prefix: &str) -> io::Result<TempDir> {
    TempDir::new(prefix)
}

/// Write a file, creating parent directories as needed.
pub fn write_file(path: &Path, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)
}

/// Read a whole file.
pub fn read_file(path: &Path) -> io::Result<Vec<u8>> {
    fs::read(path)
}

fn relative(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Snapshot every regular file under `root`, keyed by its `/`-separated
/// relative path, in sorted order. Symbolic links are recorded as
/// `"<relative>@"` with the link target as value so stray links are visible.
/// A missing root yields an empty map (useful to assert "nothing was written").
pub fn tree_snapshot(root: &Path) -> io::Result<BTreeMap<String, Vec<u8>>> {
    let mut out = BTreeMap::new();
    match fs::symlink_metadata(root) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    collect_files(root, root, &mut out)?;
    Ok(out)
}

fn collect_files(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) -> io::Result<()> {
    let mut children: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(dir)? {
        children.push(entry?.path());
    }
    children.sort();
    for path in children {
        let meta = fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() {
            let target = fs::read_link(&path)?;
            out.insert(
                format!("{}@", relative(root, &path)),
                target.to_string_lossy().as_bytes().to_vec(),
            );
        } else if meta.is_dir() {
            collect_files(root, &path, out)?;
        } else {
            out.insert(relative(root, &path), fs::read(&path)?);
        }
    }
    Ok(())
}

/// Sorted relative paths of every entry under `root` (`/`-separated).
/// Directories are suffixed with `/`, symbolic links with `@` plus their
/// target. A missing root yields an empty list.
pub fn tree_entries(root: &Path) -> io::Result<Vec<String>> {
    let mut out = Vec::new();
    match fs::symlink_metadata(root) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    collect_entries(root, root, &mut out)?;
    out.sort();
    Ok(out)
}

fn collect_entries(root: &Path, dir: &Path, out: &mut Vec<String>) -> io::Result<()> {
    let mut children: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(dir)? {
        children.push(entry?.path());
    }
    children.sort();
    for path in children {
        let meta = fs::symlink_metadata(&path)?;
        let rel = relative(root, &path);
        if meta.file_type().is_symlink() {
            let target = fs::read_link(&path)?;
            out.push(format!("{rel}@ -> {}", target.display()));
        } else if meta.is_dir() {
            out.push(format!("{rel}/"));
            collect_entries(root, &path, out)?;
        } else {
            out.push(rel);
        }
    }
    Ok(())
}

/// Deterministic sample tree used by create/extract round-trip tests.
/// Returns the sorted relative file names written under `root`.
pub fn sample_tree(root: &Path) -> io::Result<Vec<String>> {
    fs::create_dir_all(root)?;
    write_file(&root.join("hello.txt"), b"hello tuckvyn\n")?;
    write_file(&root.join("empty.txt"), b"")?;
    write_file(
        &root.join("docs").join("readme.md"),
        b"# Tuckvyn sample\n\nArchive me.\n",
    )?;
    let pattern: Vec<u8> = (0..=255u8).cycle().take(4096).collect();
    write_file(&root.join("data").join("numbers.bin"), &pattern)?;
    write_file(
        &root.join("nested").join("deep").join("leaf.txt"),
        b"leaf\n",
    )?;
    write_file(
        &root.join("unicode").join("\u{8bf4}\u{660e}.txt"),
        "\u{4f60}\u{597d}\u{ff0c}Tuckvyn\n".as_bytes(),
    )?;
    let mut names: Vec<String> = tree_snapshot(root)?.into_keys().collect();
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_dirs_are_unique_and_removed_on_drop() {
        let a = TempDir::new("tuckvyn-test").unwrap();
        let b = TempDir::new("tuckvyn-test").unwrap();
        assert_ne!(a.path(), b.path());
        let root = a.path().to_path_buf();
        assert!(root.is_dir());
        a.write_file("sub/file.txt", b"data").unwrap();
        assert!(root.join("sub/file.txt").is_file());
        drop(a);
        assert!(!root.exists());
        drop(b);
    }

    #[test]
    fn write_read_and_snapshot() {
        let dir = TempDir::new("tuckvyn-test").unwrap();
        dir.write_file("a.txt", b"one").unwrap();
        dir.write_file("nested/b.bin", [0u8, 1, 2, 255]).unwrap();
        dir.write_file("nested/empty", b"").unwrap();
        assert_eq!(dir.read_file("a.txt").unwrap(), b"one");
        assert!(dir.exists("nested/b.bin"));
        assert!(!dir.exists("missing"));
        let snapshot = tree_snapshot(dir.path()).unwrap();
        let keys: Vec<&String> = snapshot.keys().collect();
        assert_eq!(keys, vec!["a.txt", "nested/b.bin", "nested/empty"]);
        assert_eq!(snapshot["nested/b.bin"], vec![0u8, 1, 2, 255]);
        assert!(snapshot["nested/empty"].is_empty());
        let entries = tree_entries(dir.path()).unwrap();
        assert_eq!(
            entries,
            vec!["a.txt", "nested/", "nested/b.bin", "nested/empty"]
        );
    }

    #[test]
    fn missing_root_yields_empty_results() {
        let dir = TempDir::new("tuckvyn-test").unwrap();
        let missing = dir.child("does-not-exist");
        assert!(tree_snapshot(&missing).unwrap().is_empty());
        assert!(tree_entries(&missing).unwrap().is_empty());
    }

    #[test]
    fn sample_tree_is_deterministic() {
        let dir = TempDir::new("tuckvyn-test").unwrap();
        let root = dir.subdir("sample").unwrap();
        let names = sample_tree(&root).unwrap();
        assert_eq!(
            names,
            vec![
                "data/numbers.bin",
                "docs/readme.md",
                "empty.txt",
                "hello.txt",
                "nested/deep/leaf.txt",
                "unicode/\u{8bf4}\u{660e}.txt",
            ]
        );
        assert_eq!(
            read_file(&root.join("hello.txt")).unwrap(),
            b"hello tuckvyn\n"
        );
        let numbers = read_file(&root.join("data").join("numbers.bin")).unwrap();
        assert_eq!(numbers.len(), 4096);
        assert_eq!(&numbers[..4], &[0u8, 1, 2, 3]);
        // Running twice is idempotent.
        assert_eq!(sample_tree(&root).unwrap(), names);
    }

    #[cfg(unix)]
    #[test]
    fn snapshot_marks_symlinks() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new("tuckvyn-test").unwrap();
        let target = dir.write_file("target.txt", b"x").unwrap();
        symlink(&target, dir.child("link")).unwrap();
        let snapshot = tree_snapshot(dir.path()).unwrap();
        assert!(snapshot.contains_key("link@"));
        let entries = tree_entries(dir.path()).unwrap();
        assert!(entries.iter().any(|e| e.starts_with("link@ -> ")));
        assert!(entries.iter().any(|e| e == "target.txt"));
    }
}
