//! Bounded drag-out cache (F-05 cache baseline).
//!
//! CPUI's `DragOut::files` only hands real filesystem paths to the target
//! (Explorer, Finder, a file manager). The v0.3 baseline therefore pre-extracts
//! the dragged entry (or the whole dragged directory) into a private cache
//! directory before the drag starts:
//!
//! * cache root: `<system temp>/Tuckvyn/dragout` — a namespace of our own, never
//!   inside the archive's folder and never inside an extraction destination;
//! * layout: `<root>/s<session>/t<task_id>/<archive path>` — the archive's own
//!   relative paths are kept, so a dragged directory arrives with its tree;
//! * quota: default 1 GiB, configurable between 256 MiB and 8 GiB
//!   (`drag_cache_quota_mb` in the preferences file). A task larger than the
//!   quota is refused before anything is written; older tasks are evicted
//!   least-recently-used until the new one fits;
//! * cleanup: leftover task directories from a previous run are removed at
//!   startup ([`DragoutCache::sweep`]), and every task directory is removed on
//!   cancel, failure, archive switch, explicit "清理缓存" and process exit
//!   ([`DragoutCache::clear`] / `Drop`).
//!
//! The cache manager is deliberately independent from `tuckvyn-app`: it only
//! deals with directories and byte counts, the extraction itself goes through
//! the existing `ArchiveSession::extract_entry_with` API.

use std::path::{Path, PathBuf};

use crate::util::format_size;

/// Default cache quota in MiB (1 GiB).
pub const DEFAULT_QUOTA_MB: u64 = 1024;
/// Smallest configurable cache quota in MiB (256 MiB).
pub const MIN_QUOTA_MB: u64 = 256;
/// Largest configurable cache quota in MiB (8 GiB).
pub const MAX_QUOTA_MB: u64 = 8192;
/// Sub-directory of the system temp directory that holds drag-out caches.
pub const CACHE_NAMESPACE: &str = "Tuckvyn";
/// Name of the drag-out cache directory inside [`CACHE_NAMESPACE`].
pub const CACHE_DIR_NAME: &str = "dragout";

/// Clamp a quota in MiB to the supported 256 MiB – 8 GiB range.
pub fn clamp_quota_mb(mb: u64) -> u64 {
    mb.clamp(MIN_QUOTA_MB, MAX_QUOTA_MB)
}

/// The default cache root: `<system temp>/Tuckvyn/dragout`.
pub fn default_root() -> PathBuf {
    std::env::temp_dir()
        .join(CACHE_NAMESPACE)
        .join(CACHE_DIR_NAME)
}

/// Why a drag-out cache task could not be prepared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DragoutError {
    /// The task needs more bytes than the whole cache quota.
    Quota { needed: u64, quota: u64 },
    /// The cache directory could not be created or written.
    Io(String),
}

impl std::fmt::Display for DragoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DragoutError::Quota { needed, quota } => write!(
                f,
                "需要 {}，超过拖出缓存上限 {}（可在首选项中调整 drag_cache_quota_mb，范围 256 MB–8 GB）",
                format_size(*needed),
                format_size(*quota)
            ),
            DragoutError::Io(message) => write!(f, "无法写入拖出缓存：{message}"),
        }
    }
}

impl std::error::Error for DragoutError {}

/// A prepared task directory inside the cache, ready to receive extracted
/// entries. Dropping it without [`DragoutCache::commit_task`] leaves cleanup
/// to [`DragoutCache::discard_task`] (or the cache's own `Drop`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheTask {
    /// Cache-wide task id (unique for the lifetime of the cache).
    pub id: u64,
    /// Directory the task's entries are extracted into.
    pub dir: PathBuf,
}

#[derive(Clone, Debug)]
struct TaskEntry {
    id: u64,
    dir: PathBuf,
    bytes: u64,
    last_used: u64,
}

/// Quota-managed cache of pre-extracted drag-out tasks.
pub struct DragoutCache {
    root: PathBuf,
    quota_bytes: u64,
    next_id: u64,
    clock: u64,
    tasks: Vec<TaskEntry>,
}

impl DragoutCache {
    /// Create a cache rooted at `root` with a quota in MiB (clamped to
    /// 256 MiB – 8 GiB). Nothing is created on disk until the first task.
    pub fn new(root: PathBuf, quota_mb: u64) -> Self {
        Self {
            root,
            quota_bytes: clamp_quota_mb(quota_mb) * 1024 * 1024,
            next_id: 1,
            clock: 0,
            tasks: Vec::new(),
        }
    }

    #[cfg(test)]
    pub fn quota_bytes(&self) -> u64 {
        self.quota_bytes
    }

    #[cfg(test)]
    pub fn quota_mb(&self) -> u64 {
        self.quota_bytes / (1024 * 1024)
    }

    /// Change the quota (clamped) and evict least-recently-used tasks until
    /// the cache fits again.
    pub fn set_quota_mb(&mut self, quota_mb: u64) {
        self.quota_bytes = clamp_quota_mb(quota_mb) * 1024 * 1024;
        self.evict_until(self.quota_bytes);
    }

    /// Bytes currently accounted for across all live tasks.
    pub fn used_bytes(&self) -> u64 {
        self.tasks.iter().map(|task| task.bytes).sum()
    }

    /// Number of live tasks.
    #[cfg(test)]
    pub fn task_count(&self) -> usize {
        self.tasks.len()
    }

    /// Whether `id` is still a live task (not evicted, discarded or cleared).
    pub fn contains(&self, id: u64) -> bool {
        self.tasks.iter().any(|task| task.id == id)
    }

    /// Directory of a live task.
    pub fn dir_of(&self, id: u64) -> Option<&Path> {
        self.tasks
            .iter()
            .find(|task| task.id == id)
            .map(|task| task.dir.as_path())
    }

    /// "已用 X / 上限 Y" summary for the UI.
    pub fn usage_text(&self) -> String {
        format!(
            "拖出缓存：已用 {} / 上限 {}（{} 项）",
            format_size(self.used_bytes()),
            format_size(self.quota_bytes),
            self.tasks.len()
        )
    }

    /// Reserve a task directory for `declared_bytes` of uncompressed data.
    ///
    /// A task that cannot fit in the whole quota is refused before anything is
    /// written; otherwise least-recently-used tasks are evicted until the new
    /// task fits. The returned directory is empty and lives under
    /// `<root>/s<session>/t<id>`.
    pub fn prepare_task(
        &mut self,
        session_id: u64,
        declared_bytes: u64,
    ) -> Result<CacheTask, DragoutError> {
        if declared_bytes > self.quota_bytes {
            return Err(DragoutError::Quota {
                needed: declared_bytes,
                quota: self.quota_bytes,
            });
        }
        self.evict_until(self.quota_bytes.saturating_sub(declared_bytes));
        let id = self.next_id;
        self.next_id += 1;
        self.clock += 1;
        let dir = self
            .root
            .join(format!("s{session_id}"))
            .join(format!("t{id}"));
        std::fs::create_dir_all(&dir).map_err(|error| DragoutError::Io(error.to_string()))?;
        self.tasks.push(TaskEntry {
            id,
            dir: dir.clone(),
            bytes: declared_bytes,
            last_used: self.clock,
        });
        Ok(CacheTask { id, dir })
    }

    /// Record the real on-disk size of a finished task. If the extracted data
    /// exceeds the whole quota the task is discarded and `Err(Quota)` returned;
    /// otherwise other tasks are evicted until the actual size fits.
    pub fn commit_task(&mut self, id: u64, actual_bytes: u64) -> Result<(), DragoutError> {
        if actual_bytes > self.quota_bytes {
            self.discard_task(id);
            return Err(DragoutError::Quota {
                needed: actual_bytes,
                quota: self.quota_bytes,
            });
        }
        loop {
            let others: u64 = self
                .tasks
                .iter()
                .filter(|task| task.id != id)
                .map(|task| task.bytes)
                .sum();
            if others + actual_bytes <= self.quota_bytes {
                break;
            }
            let Some(oldest) = self
                .tasks
                .iter()
                .filter(|task| task.id != id)
                .min_by_key(|task| task.last_used)
                .map(|task| task.id)
            else {
                break;
            };
            self.remove_task(oldest);
        }
        self.clock += 1;
        if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
            task.bytes = actual_bytes;
            task.last_used = self.clock;
        }
        Ok(())
    }

    /// Mark a task as most recently used (it was just dragged out).
    pub fn touch(&mut self, id: u64) {
        self.clock += 1;
        if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
            task.last_used = self.clock;
        }
    }

    /// Remove one task and its directory (cancel, failure, archive switch).
    pub fn discard_task(&mut self, id: u64) {
        self.remove_task(id);
    }

    /// Remove every task directory and the cache root. Returns the number of
    /// tasks removed.
    pub fn clear(&mut self) -> usize {
        let removed = self.tasks.len();
        for task in self.tasks.drain(..) {
            let _ = std::fs::remove_dir_all(&task.dir);
        }
        let _ = std::fs::remove_dir_all(&self.root);
        removed
    }

    /// Remove leftover task directories from a previous run under `root`
    /// (startup cleanup). Returns the number of child directories removed.
    pub fn sweep(root: &Path) -> usize {
        let Ok(entries) = std::fs::read_dir(root) else {
            return 0;
        };
        let mut removed = 0usize;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if std::fs::remove_dir_all(&path).is_ok() {
                    removed += 1;
                }
            } else {
                let _ = std::fs::remove_file(&path);
            }
        }
        // Only succeeds when the root is empty again.
        let _ = std::fs::remove_dir(root);
        removed
    }

    fn evict_until(&mut self, budget: u64) {
        while self.used_bytes() > budget {
            let Some(oldest) = self
                .tasks
                .iter()
                .min_by_key(|task| task.last_used)
                .map(|task| task.id)
            else {
                break;
            };
            self.remove_task(oldest);
        }
    }

    fn remove_task(&mut self, id: u64) {
        if let Some(position) = self.tasks.iter().position(|task| task.id == id) {
            let task = self.tasks.remove(position);
            let _ = std::fs::remove_dir_all(&task.dir);
            // Remove the per-session parent when it became empty.
            if let Some(parent) = task.dir.parent() {
                let _ = std::fs::remove_dir(parent);
            }
        }
    }
}

impl Drop for DragoutCache {
    fn drop(&mut self) {
        // Process exit / archive switch: never leave staged payloads behind.
        self.clear();
    }
}

/// Entry paths to extract when dragging `path`: the entry itself plus, for a
/// directory, every descendant (a dragged directory arrives with its tree).
/// Returns an empty list when the entry is unknown.
pub fn drag_entries(entries: &[crate::api::ArchiveEntry], path: &str) -> Vec<String> {
    let target = path.trim_matches('/');
    let Some(entry) = entries.iter().find(|entry| entry.path == target) else {
        return Vec::new();
    };
    if !entry.is_dir {
        return vec![entry.path.clone()];
    }
    let prefix = format!("{target}/");
    let mut out = vec![entry.path.clone()];
    for entry in entries {
        if entry.path.starts_with(&prefix) {
            out.push(entry.path.clone());
        }
    }
    out
}

/// Sum of the declared uncompressed sizes of `targets`. Returns `None` when
/// any file entry has no declared size (the cache then relies on the real
/// on-disk measurement at commit time).
pub fn declared_bytes(entries: &[crate::api::ArchiveEntry], targets: &[String]) -> Option<u64> {
    let mut total = 0u64;
    for target in targets {
        let entry = entries.iter().find(|entry| &entry.path == target)?;
        if entry.is_dir {
            continue;
        }
        total = total.checked_add(entry.size?)?;
    }
    Some(total)
}

/// Where `entry_path` ends up inside a task directory: the archive's relative
/// path is kept. Path segments that could escape the task directory (`.`,
/// `..`, empty, drive prefixes) are skipped so the result always stays inside
/// `task_dir`.
pub fn cached_path(task_dir: &Path, entry_path: &str) -> PathBuf {
    let mut out = task_dir.to_path_buf();
    for segment in entry_path.split(['/', '\\']) {
        let segment = segment.trim();
        if segment.is_empty() || segment == "." || segment == ".." || segment.contains(':') {
            continue;
        }
        out.push(segment);
    }
    out
}

/// Total size of the regular files under `path` (0 when `path` is missing).
pub fn dir_size(path: &Path) -> u64 {
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if metadata.is_file() {
        return metadata.len();
    }
    if !metadata.is_dir() {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| dir_size(&entry.path()))
        .fold(0u64, u64::saturating_add)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ArchiveEntry;

    fn temp_root(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "tuckvyn-dragout-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ))
    }

    fn entry(path: &str, is_dir: bool, size: Option<u64>) -> ArchiveEntry {
        ArchiveEntry {
            path: path.to_string(),
            is_dir,
            size,
            packed_size: size.map(|size| size / 2),
            modified: None,
            encrypted: false,
        }
    }

    const MIB: u64 = 1024 * 1024;

    #[test]
    fn quota_is_clamped_and_usage_text_shows_used_and_limit() {
        let root = temp_root("clamp");
        let mut cache = DragoutCache::new(root.clone(), 1);
        assert_eq!(cache.quota_mb(), MIN_QUOTA_MB);
        cache.set_quota_mb(999_999);
        assert_eq!(cache.quota_mb(), MAX_QUOTA_MB);
        cache.set_quota_mb(512);
        assert_eq!(cache.quota_mb(), 512);
        assert_eq!(clamp_quota_mb(0), MIN_QUOTA_MB);
        assert_eq!(clamp_quota_mb(1024), 1024);
        let usage = cache.usage_text();
        assert!(usage.contains("已用"), "usage: {usage}");
        assert!(usage.contains("上限"), "usage: {usage}");
        assert!(usage.contains("0 B"), "usage: {usage}");
        assert!(!root.exists(), "creating the cache must not touch the disk");
    }

    #[test]
    fn lru_eviction_keeps_the_cache_within_quota() {
        let root = temp_root("lru");
        let mut cache = DragoutCache::new(root.clone(), 256);
        let t1 = cache.prepare_task(1, 100 * MIB).unwrap();
        std::fs::write(t1.dir.join("a.bin"), b"a").unwrap();
        cache.commit_task(t1.id, 100 * MIB).unwrap();
        let t2 = cache.prepare_task(1, 100 * MIB).unwrap();
        cache.commit_task(t2.id, 100 * MIB).unwrap();
        let t3 = cache.prepare_task(1, 100 * MIB).unwrap();
        cache.commit_task(t3.id, 100 * MIB).unwrap();
        // 300 MiB declared in a 256 MiB cache: the oldest task (t1) was evicted.
        assert!(!cache.contains(t1.id));
        assert!(!t1.dir.exists(), "evicted task directory must be removed");
        assert!(cache.contains(t2.id) && cache.contains(t3.id));
        assert_eq!(cache.used_bytes(), 200 * MIB);
        assert_eq!(cache.task_count(), 2);

        // t2 was just used, so t3 is now the least recently used one.
        cache.touch(t2.id);
        let t4 = cache.prepare_task(2, 100 * MIB).unwrap();
        cache.commit_task(t4.id, 100 * MIB).unwrap();
        assert!(cache.contains(t2.id));
        assert!(!cache.contains(t3.id));
        assert!(cache.contains(t4.id));
        assert!(cache.used_bytes() <= cache.quota_bytes());
        assert!(t4.dir.starts_with(root.join("s2")));
        drop(cache);
        assert!(!root.exists(), "dropping the cache removes the root");
    }

    #[test]
    fn a_task_larger_than_the_quota_is_refused_before_writing() {
        let root = temp_root("over");
        let mut cache = DragoutCache::new(root.clone(), 256);
        let keep = cache.prepare_task(1, 10 * MIB).unwrap();
        cache.commit_task(keep.id, 10 * MIB).unwrap();
        let error = cache.prepare_task(1, 300 * MIB).unwrap_err();
        assert!(matches!(error, DragoutError::Quota { .. }));
        assert!(error.to_string().contains("拖出缓存上限"));
        assert!(cache.contains(keep.id), "a refused task evicts nothing");
        assert_eq!(cache.used_bytes(), 10 * MIB);

        // An unexpected real size above the quota discards the task.
        let task = cache.prepare_task(1, 10 * MIB).unwrap();
        let error = cache.commit_task(task.id, 300 * MIB).unwrap_err();
        assert!(matches!(error, DragoutError::Quota { .. }));
        assert!(!cache.contains(task.id));
        assert!(!task.dir.exists());
        assert!(cache.contains(keep.id));
    }

    #[test]
    fn shrinking_the_quota_evicts_until_it_fits() {
        let root = temp_root("shrink");
        let mut cache = DragoutCache::new(root.clone(), 512);
        let t1 = cache.prepare_task(1, 100 * MIB).unwrap();
        cache.commit_task(t1.id, 100 * MIB).unwrap();
        let t2 = cache.prepare_task(1, 100 * MIB).unwrap();
        cache.commit_task(t2.id, 100 * MIB).unwrap();
        let t3 = cache.prepare_task(1, 100 * MIB).unwrap();
        cache.commit_task(t3.id, 100 * MIB).unwrap();
        cache.set_quota_mb(256);
        assert!(cache.used_bytes() <= cache.quota_bytes());
        assert!(!cache.contains(t1.id));
        assert!(cache.contains(t2.id) && cache.contains(t3.id));
    }

    #[test]
    fn discard_clear_and_sweep_remove_directories() {
        let root = temp_root("cleanup");
        let mut cache = DragoutCache::new(root.clone(), 256);
        let t1 = cache.prepare_task(1, MIB).unwrap();
        std::fs::create_dir_all(t1.dir.join("docs")).unwrap();
        std::fs::write(t1.dir.join("docs").join("a.txt"), b"hello").unwrap();
        cache.commit_task(t1.id, 5).unwrap();
        let t2 = cache.prepare_task(1, MIB).unwrap();
        std::fs::write(t2.dir.join("b.txt"), b"world").unwrap();
        cache.commit_task(t2.id, 5).unwrap();
        cache.discard_task(t1.id);
        assert!(!cache.contains(t1.id));
        assert!(!t1.dir.exists());
        assert_eq!(cache.clear(), 1);
        assert!(!t2.dir.exists());
        assert_eq!(cache.task_count(), 0);
        assert_eq!(cache.used_bytes(), 0);

        // Startup sweep removes leftovers from a crashed run.
        let leftover = root.join("s7").join("t99");
        std::fs::create_dir_all(&leftover).unwrap();
        std::fs::write(leftover.join("x.bin"), b"leftover").unwrap();
        assert_eq!(DragoutCache::sweep(&root), 1);
        assert!(!root.exists());
        assert_eq!(
            DragoutCache::sweep(&root),
            0,
            "sweeping a missing root is a no-op"
        );
    }

    #[test]
    fn drag_entries_expands_directories_and_keeps_files() {
        let entries = vec![
            entry("docs", true, None),
            entry("docs/readme.txt", false, Some(10)),
            entry("docs/sub", true, None),
            entry("docs/sub/deep.txt", false, Some(4)),
            entry("docs2/other.txt", false, Some(7)),
            entry("notes.txt", false, Some(6)),
        ];
        assert_eq!(
            drag_entries(&entries, "docs"),
            vec![
                "docs".to_string(),
                "docs/readme.txt".to_string(),
                "docs/sub".to_string(),
                "docs/sub/deep.txt".to_string(),
            ]
        );
        assert_eq!(
            drag_entries(&entries, "notes.txt"),
            vec!["notes.txt".to_string()]
        );
        assert_eq!(
            drag_entries(&entries, "/docs/"),
            drag_entries(&entries, "docs")
        );
        assert!(drag_entries(&entries, "missing").is_empty());

        let targets = drag_entries(&entries, "docs");
        assert_eq!(declared_bytes(&entries, &targets), Some(14));
        assert_eq!(
            declared_bytes(&entries, &["notes.txt".to_string()]),
            Some(6)
        );
        // A directory with an unknown-size descendant is unknown as a whole.
        let unknown = vec![
            entry("d", true, None),
            entry("d/x.bin", false, None),
            entry("d/y.bin", false, Some(3)),
        ];
        let targets = drag_entries(&unknown, "d");
        assert_eq!(declared_bytes(&unknown, &targets), None);
    }

    #[test]
    fn cached_path_keeps_archive_layout_and_stays_inside_the_task() {
        let task = PathBuf::from(r"C:\temp\Tuckvyn\dragout\s1\t1");
        assert_eq!(
            cached_path(&task, "docs/readme.txt"),
            task.join("docs").join("readme.txt")
        );
        assert_eq!(cached_path(&task, "notes.txt"), task.join("notes.txt"));
        // Traversal segments are dropped, never resolved.
        assert_eq!(
            cached_path(&task, "../../evil/./x.txt"),
            task.join("evil").join("x.txt")
        );
        assert_eq!(cached_path(&task, r"..\..\evil.txt"), task.join("evil.txt"));
        assert_eq!(
            cached_path(&task, "C:/Windows/x.dll"),
            task.join("Windows").join("x.dll")
        );
        assert!(cached_path(&task, "a/b").starts_with(&task));
    }

    #[test]
    fn dir_size_sums_nested_files() {
        let root = temp_root("size");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs").join("a.txt"), b"hello").unwrap();
        std::fs::write(root.join("b.txt"), b"world!").unwrap();
        assert_eq!(dir_size(&root), 11);
        assert_eq!(dir_size(&root.join("b.txt")), 6);
        assert_eq!(dir_size(&root.join("missing")), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn default_root_uses_own_namespace_under_temp() {
        let root = default_root();
        assert!(root.starts_with(std::env::temp_dir()));
        assert!(root.ends_with(CACHE_DIR_NAME));
        assert_eq!(
            root.parent().and_then(|p| p.file_name()),
            Some(std::ffi::OsStr::new(CACHE_NAMESPACE))
        );
    }
}
