//! Short-lived aggregation of multi-select `compress-zip` invocations.
//!
//! Explorer launches a classic context-menu verb once per selected item, even
//! for `MultiSelectModel=Player` verbs. To turn "compress the selected items"
//! into one archive, the first `tuckvyn shell run compress-zip <path>`
//! invocation for a folder becomes the *leader*: it creates a private session
//! directory under the system temp directory, waits briefly for sibling
//! invocations to drop their paths, then claims the session and compresses all
//! collected paths in one `create` call. The siblings (*followers*) write one
//! request file and exit immediately.
//!
//! Cleanup guarantees:
//!
//! * The leader owns a [`SessionGuard`] whose `Drop` removes the claimed
//!   session directory, so normal completion, errors and panics all clean up.
//! * If the leader is killed hard, the session directory stays behind. Every
//!   invocation sweeps `s-*` directories older than
//!   [`AggregationTiming::stale_after`] (default 10 minutes), and a follower
//!   that finds a stale session for its own folder removes it and starts a new
//!   election instead of appending to a dead leader.
//! * Request files are written to a hidden temporary name and renamed into
//!   place, so the leader never reads a half-written path.
//!
//! Only valid UTF-8 paths participate in aggregation; any other path is
//! processed directly by its own invocation.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::ShellError;

/// Directory under the system temp directory that holds aggregation sessions.
pub const AGGREGATION_DIR: &str = "tuckvyn-shell-agg";

const SESSION_PREFIX: &str = "s-";
const REQUESTS_DIR: &str = "requests";
const OWNER_FILE: &str = "owner";
const ELECTION_ATTEMPTS: u32 = 5;
const CLAIM_ATTEMPTS: u32 = 20;
const POLL: Duration = Duration::from_millis(5);

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Tunable timing for [`collect_compress_paths`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregationTiming {
    /// Quiet period after the last collected request before the leader stops
    /// waiting. Also the initial wait when no follower shows up at all.
    pub settle: Duration,
    /// Hard upper bound on how long the leader waits for followers.
    pub max_wait: Duration,
    /// Age after which an abandoned session directory is considered stale.
    pub stale_after: Duration,
    /// Base directory for sessions; defaults to `<temp>/tuckvyn-shell-agg`.
    pub base_dir: Option<PathBuf>,
}

impl Default for AggregationTiming {
    fn default() -> Self {
        Self {
            // Explorer starts one process per selected item; cold starts on a
            // loaded machine can be staggered by a few hundred milliseconds, so
            // the quiet window has to cover that without making a single-item
            // compression feel slow.
            settle: Duration::from_millis(400),
            max_wait: Duration::from_millis(3000),
            stale_after: Duration::from_secs(10 * 60),
            base_dir: None,
        }
    }
}

impl AggregationTiming {
    /// Base directory in which session directories are created.
    pub fn base_dir(&self) -> PathBuf {
        self.base_dir
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join(AGGREGATION_DIR))
    }
}

/// Removes a claimed session directory when dropped (including on panic).
#[derive(Debug)]
pub struct SessionGuard {
    dir: PathBuf,
}

impl SessionGuard {
    /// The claimed session directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Result of [`collect_compress_paths`].
#[derive(Debug)]
pub struct Collected {
    /// Paths to compress, leader's own paths first. Empty for a follower.
    pub paths: Vec<PathBuf>,
    /// True when this invocation should run the archive creation.
    pub leader: bool,
    /// Held by the leader until the archive has been created; dropping it
    /// removes the claimed session directory.
    pub guard: Option<SessionGuard>,
}

/// Decides whether this `compress-zip` invocation creates the archive.
///
/// * More than one path in a single invocation: this process is the leader for
///   exactly those paths, without any session or waiting.
/// * Exactly one path: join the folder's live session as a follower, or become
///   the leader, wait up to [`AggregationTiming::max_wait`] for siblings, and
///   return the deduplicated paths to compress.
/// * Empty: a usage error.
pub fn collect_compress_paths(
    paths: &[PathBuf],
    timing: &AggregationTiming,
) -> Result<Collected, ShellError> {
    if paths.is_empty() {
        return Err(ShellError::Usage(
            "compress-zip requires at least one path".to_string(),
        ));
    }
    if paths.len() > 1 {
        return Ok(Collected {
            paths: dedupe(paths),
            leader: true,
            guard: None,
        });
    }
    let own = paths[0].clone();
    if own.to_str().is_none() {
        // Not valid UTF-8: cannot be exchanged with siblings; process directly.
        return Ok(Collected {
            paths: vec![own],
            leader: true,
            guard: None,
        });
    }
    let base = timing.base_dir();
    fs::create_dir_all(&base).map_err(|error| ShellError::io(&base, error))?;
    sweep_stale(&base, timing.stale_after);
    let key = session_key(&own);
    let session = base.join(format!("{SESSION_PREFIX}{key}"));
    for attempt in 0..ELECTION_ATTEMPTS {
        match fs::create_dir(&session) {
            Ok(()) => return lead(&base, &session, &key, own, timing),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if is_stale(&session, timing.stale_after) {
                    // Abandoned session from a killed leader: reclaim it.
                    let _ = fs::remove_dir_all(&session);
                    continue;
                }
                match append_request(&session, &own) {
                    Ok(()) => {
                        return Ok(Collected {
                            paths: Vec::new(),
                            leader: false,
                            guard: None,
                        });
                    }
                    Err(error) => {
                        // The leader may have claimed/removed the session between
                        // our election check and the request write: retry.
                        let vanished = !session.exists()
                            || matches!(
                                error.kind(),
                                io::ErrorKind::NotFound | io::ErrorKind::AlreadyExists
                            );
                        if vanished && attempt + 1 < ELECTION_ATTEMPTS {
                            std::thread::sleep(POLL);
                            continue;
                        }
                        return Err(ShellError::io(&session, error));
                    }
                }
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(ShellError::io(&session, error)),
        }
    }
    // Lost every election race: process this invocation's own path directly.
    Ok(Collected {
        paths: vec![own],
        leader: true,
        guard: None,
    })
}

/// Leader path: wait for followers, claim the session, collect their paths.
fn lead(
    base: &Path,
    session: &Path,
    key: &str,
    own: PathBuf,
    timing: &AggregationTiming,
) -> Result<Collected, ShellError> {
    let _ = fs::write(
        session.join(OWNER_FILE),
        format!("pid={}\nnonce={}\n", std::process::id(), nonce()),
    );
    let requests = session.join(REQUESTS_DIR);
    let _ = fs::create_dir_all(&requests);

    let start = Instant::now();
    let mut seen: HashSet<String> = HashSet::new();
    let mut gathered: Vec<PathBuf> = Vec::new();
    let mut ever_new = false;
    let mut last_new = start;
    loop {
        let fresh = take_new_requests(&requests, &mut seen);
        if !fresh.is_empty() {
            ever_new = true;
            last_new = Instant::now();
            gathered.extend(fresh);
        }
        let elapsed = start.elapsed();
        if elapsed >= timing.max_wait {
            break;
        }
        if ever_new {
            if last_new.elapsed() >= timing.settle {
                break;
            }
        } else if elapsed >= timing.settle {
            break;
        }
        std::thread::sleep(POLL.min(timing.settle.max(Duration::from_millis(1))));
    }

    // Claim the session by renaming it. A late follower then fails to append
    // and starts its own election instead of writing into a dying session.
    let claimed = base.join(format!("{SESSION_PREFIX}{key}-claimed-{}", nonce()));
    let mut guard: Option<SessionGuard> = None;
    for _ in 0..CLAIM_ATTEMPTS {
        match fs::rename(session, &claimed) {
            Ok(()) => {
                guard = Some(SessionGuard {
                    dir: claimed.clone(),
                });
                break;
            }
            Err(_) => std::thread::sleep(POLL),
        }
    }
    if guard.is_some() {
        // Pick up requests that landed between the last scan and the rename.
        let claimed_requests = claimed.join(REQUESTS_DIR);
        gathered.extend(take_new_requests(&claimed_requests, &mut seen));
    } else {
        // Could not claim (an open handle on the directory). Read what is there
        // and leave the directory to the stale sweep rather than deleting a
        // session that a concurrent follower might still be using.
        gathered.extend(take_new_requests(&requests, &mut seen));
    }

    let mut all = Vec::with_capacity(gathered.len() + 1);
    all.push(own);
    all.extend(gathered);
    Ok(Collected {
        paths: dedupe(&all),
        leader: true,
        guard,
    })
}

/// Follower path: write one request file into the live session.
fn append_request(session: &Path, path: &Path) -> io::Result<()> {
    let dir = session.join(REQUESTS_DIR);
    match fs::create_dir(&dir) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let tmp = dir.join(format!(".{}.tmp", nonce()));
    fs::write(&tmp, path.to_string_lossy().as_bytes())?;
    let final_path = dir.join(format!("{}.req", nonce()));
    match fs::rename(&tmp, &final_path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_file(&tmp);
            Err(error)
        }
    }
}

/// Reads request files not yet seen, in chronological (file name) order.
fn take_new_requests(dir: &Path, seen: &mut HashSet<String>) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<OsString> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let text = name.to_string_lossy().into_owned();
            if text.starts_with('.') || !text.ends_with(".req") {
                None
            } else {
                Some(name)
            }
        })
        .collect();
    names.sort();
    let mut out = Vec::new();
    for name in names {
        let key = name.to_string_lossy().into_owned();
        if !seen.insert(key) {
            continue;
        }
        let file = dir.join(&name);
        if let Ok(text) = fs::read_to_string(&file) {
            let text = text.trim_end_matches(['\r', '\n']);
            if !text.is_empty() {
                out.push(PathBuf::from(text));
            }
        }
    }
    out
}

fn sweep_stale(base: &Path, stale_after: Duration) {
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with(SESSION_PREFIX) {
            continue;
        }
        let path = entry.path();
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if metadata.is_dir() && is_older_than(&metadata, stale_after) {
            let _ = fs::remove_dir_all(&path);
        }
    }
}

fn is_stale(session: &Path, stale_after: Duration) -> bool {
    match fs::metadata(session) {
        Ok(metadata) => is_older_than(&metadata, stale_after),
        Err(_) => true,
    }
}

fn is_older_than(metadata: &fs::Metadata, age: Duration) -> bool {
    metadata
        .modified()
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|elapsed| elapsed > age)
}

/// Session key shared by invocations whose paths live in the same folder.
fn session_key(path: &Path) -> String {
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => path.to_path_buf(),
    };
    let resolved = fs::canonicalize(&parent).unwrap_or(parent);
    let mut text = resolved.to_string_lossy().into_owned();
    if cfg!(windows) {
        text = text.to_lowercase();
    }
    format!("{:016x}", fnv1a(text.as_bytes()))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn nonce() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{nanos:020}-{}-{seq:04}", std::process::id())
}

fn dedupe(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for path in paths {
        let mut key = path.to_string_lossy().into_owned();
        if cfg!(windows) {
            key = key.to_lowercase();
        }
        if seen.insert(key) {
            out.push(path.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timing(base: &Path, settle_ms: u64, max_ms: u64, stale_ms: u64) -> AggregationTiming {
        AggregationTiming {
            settle: Duration::from_millis(settle_ms),
            max_wait: Duration::from_millis(max_ms),
            stale_after: Duration::from_millis(stale_ms),
            base_dir: Some(base.to_path_buf()),
        }
    }

    fn touch(dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, name).unwrap();
        path
    }

    fn session_leftovers(base: &Path) -> Vec<String> {
        fs::read_dir(base)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn empty_paths_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let t = timing(&dir.path().join("agg"), 10, 50, 1000);
        assert!(matches!(
            collect_compress_paths(&[], &t),
            Err(ShellError::Usage(_))
        ));
    }

    #[test]
    fn multiple_paths_bypass_aggregation_and_dedupe() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("agg");
        let a = touch(dir.path(), "a.txt");
        let b = touch(dir.path(), "b.txt");
        let t = timing(&base, 10, 50, 1000);
        let collected = collect_compress_paths(&[a.clone(), b.clone(), a.clone()], &t).unwrap();
        assert!(collected.leader);
        assert_eq!(collected.paths, vec![a, b]);
        assert!(collected.guard.is_none());
        // No session directory was needed for a multi-path invocation.
        assert!(!base.exists());
    }

    #[test]
    fn lone_leader_waits_for_settle_then_cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("agg");
        let a = touch(dir.path(), "a.txt");
        let t = timing(&base, 40, 800, 60_000);
        let started = Instant::now();
        let collected = collect_compress_paths(std::slice::from_ref(&a), &t).unwrap();
        let waited = started.elapsed();
        assert!(collected.leader);
        assert_eq!(collected.paths, vec![a]);
        assert!(waited >= Duration::from_millis(35), "waited {waited:?}");
        assert!(waited < Duration::from_millis(700), "waited {waited:?}");
        let guard = collected.guard.expect("leader holds a guard");
        let session = guard.dir().to_path_buf();
        assert!(session.exists());
        drop(guard);
        assert!(!session.exists(), "guard must remove the claimed session");
        assert!(session_leftovers(&base).is_empty());
    }

    #[test]
    fn follower_writes_request_and_leader_collects_it() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("agg");
        let a = touch(dir.path(), "a.txt");
        let b = touch(dir.path(), "b.txt");
        let t = timing(&base, 150, 1500, 60_000);
        let leader_t = t.clone();
        let leader_a = a.clone();
        let leader = std::thread::spawn(move || collect_compress_paths(&[leader_a], &leader_t));
        std::thread::sleep(Duration::from_millis(40));
        let follower = collect_compress_paths(std::slice::from_ref(&b), &t).unwrap();
        assert!(!follower.leader);
        assert!(follower.paths.is_empty());
        assert!(follower.guard.is_none());
        let collected = leader.join().unwrap().unwrap();
        assert!(collected.leader);
        assert_eq!(collected.paths, vec![a, b]);
        let session = collected
            .guard
            .as_ref()
            .expect("leader holds a guard")
            .dir()
            .to_path_buf();
        drop(collected);
        assert!(!session.exists());
        assert!(session_leftovers(&base).is_empty());
    }

    #[test]
    fn three_concurrent_invocations_yield_one_leader_with_all_paths() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("agg");
        let a = touch(dir.path(), "a.txt");
        let b = touch(dir.path(), "b.txt");
        let c = touch(dir.path(), "c.txt");
        let t = timing(&base, 200, 2000, 60_000);
        let mut handles = Vec::new();
        for path in [a.clone(), b.clone(), c.clone()] {
            let t = t.clone();
            handles.push(std::thread::spawn(move || {
                collect_compress_paths(&[path], &t).unwrap()
            }));
        }
        let results: Vec<Collected> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        let leaders: Vec<&Collected> = results.iter().filter(|r| r.leader).collect();
        let followers: Vec<&Collected> = results.iter().filter(|r| !r.leader).collect();
        assert_eq!(leaders.len(), 1, "exactly one leader");
        assert_eq!(followers.len(), 2, "two followers");
        let mut got = leaders[0].paths.clone();
        got.sort();
        let mut expected = vec![a, b, c];
        expected.sort();
        assert_eq!(got, expected);
        drop(results);
        assert!(session_leftovers(&base).is_empty());
    }

    #[test]
    fn follower_joins_live_session_without_waiting_for_a_leader() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("agg");
        let a = touch(dir.path(), "a.txt");
        let b = touch(dir.path(), "b.txt");
        let t = timing(&base, 20, 300, 60_000);
        // Simulate a leader that is still alive: a fresh session directory.
        let session = base.join(format!("s-{}", session_key(&a)));
        fs::create_dir_all(&session).unwrap();
        let follower = collect_compress_paths(std::slice::from_ref(&b), &t).unwrap();
        assert!(!follower.leader);
        assert!(follower.paths.is_empty());
        let requests: Vec<PathBuf> = fs::read_dir(session.join(REQUESTS_DIR))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .collect();
        assert_eq!(requests.len(), 1);
        let text = fs::read_to_string(&requests[0]).unwrap();
        assert_eq!(PathBuf::from(text), b);
        fs::remove_dir_all(&session).unwrap();
    }

    #[test]
    fn stale_session_is_reclaimed_and_its_old_requests_are_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("agg");
        let a = touch(dir.path(), "a.txt");
        let ghost = touch(dir.path(), "ghost.txt");
        let t = timing(&base, 30, 500, 40);
        let session = base.join(format!("s-{}", session_key(&a)));
        fs::create_dir_all(session.join(REQUESTS_DIR)).unwrap();
        fs::write(
            session.join(REQUESTS_DIR).join("0001.req"),
            ghost.to_string_lossy().as_bytes(),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(90));
        let collected = collect_compress_paths(std::slice::from_ref(&a), &t).unwrap();
        assert!(
            collected.leader,
            "stale session must not capture the invocation"
        );
        assert_eq!(
            collected.paths,
            vec![a.clone()],
            "old requests are not inherited"
        );
        let claimed = collected
            .guard
            .as_ref()
            .expect("leader holds a guard")
            .dir()
            .to_path_buf();
        assert_ne!(claimed, session);
        drop(collected);
        assert!(!claimed.exists());
        assert!(!session.exists(), "stale session was removed");
        assert!(session_leftovers(&base).is_empty());
    }

    #[test]
    fn stale_sibling_sessions_are_swept() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("agg");
        let dead = base.join("s-0000000000000000");
        fs::create_dir_all(&dead).unwrap();
        fs::write(dead.join("owner"), "pid=0").unwrap();
        let other = base.join("unrelated");
        fs::create_dir_all(&other).unwrap();
        let a = touch(dir.path(), "a.txt");
        let t = timing(&base, 20, 300, 40);
        std::thread::sleep(Duration::from_millis(90));
        let collected = collect_compress_paths(std::slice::from_ref(&a), &t).unwrap();
        assert!(collected.leader);
        assert!(!dead.exists(), "abandoned session directory is swept");
        assert!(other.exists(), "unrelated directories are left alone");
        drop(collected);
        assert!(
            session_leftovers(&base)
                .iter()
                .all(|name| name == "unrelated")
        );
    }

    #[test]
    fn session_key_ignores_case_on_windows_and_separates_folders() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("sub");
        fs::create_dir_all(&sub).unwrap();
        let a = touch(dir.path(), "a.txt");
        let b = touch(&sub, "b.txt");
        assert_eq!(session_key(&a), session_key(&dir.path().join("other.txt")));
        assert_ne!(session_key(&a), session_key(&b));
    }
}
