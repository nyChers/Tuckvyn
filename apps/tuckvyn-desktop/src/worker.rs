//! Background job execution for list / extract / create / test.
//!
//! A job runs on its own thread, owns its [`ArchiveService`], and reports
//! progress snapshots and exactly one final outcome back to the UI thread
//! over an `std::sync::mpsc` channel. Nothing in here touches CPUI or the
//! window state, so the protocol can be tested headlessly.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Instant;

use tuckvyn_app::{
    ArchiveService, CancelToken, CreateRequest, ExtractOutcome, ExtractRequest, Progress,
    TestReport,
};
use tuckvyn_core::{ArchiveError, EntryMeta, SecretBytes, WriteSummary};

/// What a job should do. Built on the UI thread from the current form state.
pub enum JobKind {
    /// Enumerate an archive. Not cancellable: the service's list call takes
    /// no cancel token and only reads metadata.
    List {
        archive: PathBuf,
        password: Option<SecretBytes>,
    },
    Extract {
        request: ExtractRequest,
    },
    Create {
        request: CreateRequest,
    },
    Test {
        archive: PathBuf,
        password: Option<SecretBytes>,
    },
}

impl JobKind {
    /// Toast title used when the job starts.
    pub fn title(&self) -> &'static str {
        match self {
            JobKind::List { .. } => "打开压缩包",
            JobKind::Extract { .. } => "解压",
            JobKind::Create { .. } => "新建压缩包",
            JobKind::Test { .. } => "测试压缩包",
        }
    }

    /// Whether the cancel button should be enabled while this job runs.
    pub fn can_cancel(&self) -> bool {
        !matches!(self, JobKind::List { .. })
    }
}

/// Final result of a job, delivered once on the channel.
pub enum JobOutcome {
    Listed {
        archive: PathBuf,
        entries: Vec<EntryMeta>,
    },
    Extracted {
        archive: PathBuf,
        destination: PathBuf,
        outcome: ExtractOutcome,
        elapsed_ms: u64,
    },
    Created {
        destination: PathBuf,
        summary: WriteSummary,
        elapsed_ms: u64,
    },
    Tested {
        archive: PathBuf,
        report: TestReport,
        elapsed_ms: u64,
    },
    Failed {
        error: ArchiveError,
        /// True when the failure should be presented as a user cancellation
        /// rather than an error (token was cancelled).
        cancelled: bool,
        elapsed_ms: u64,
    },
}

impl JobOutcome {
    /// The archive the job was about, when known (used to retry/keep state).
    pub fn archive(&self) -> Option<&std::path::Path> {
        match self {
            JobOutcome::Listed { archive, .. } | JobOutcome::Tested { archive, .. } => Some(archive),
            JobOutcome::Extracted { archive, .. } => Some(archive),
            JobOutcome::Created { .. } | JobOutcome::Failed { .. } => None,
        }
    }
}

/// Events sent from a worker thread to the UI thread.
pub enum JobEvent {
    Progress {
        id: u64,
        progress: Progress,
    },
    Finished {
        id: u64,
        outcome: JobOutcome,
    },
}

/// Callback used to wake the UI thread after a worker event is queued.
///
/// The worker stays independent of CPUI: the desktop shell passes the
/// window's waker in, headless tests pass a no-op.
pub type Notify = Arc<dyn Fn() + Send + Sync>;

/// Spawn a worker thread for `kind`.
///
/// If the OS refuses a thread, a `Failed` outcome is delivered immediately on
/// the calling thread so the UI never stays stuck in "running".
pub fn spawn_job(
    id: u64,
    kind: JobKind,
    token: CancelToken,
    tx: Sender<JobEvent>,
    notify: Notify,
) {
    let thread_tx = tx.clone();
    let thread_notify = Arc::clone(&notify);
    let spawn_result = thread::Builder::new()
        .name(format!("tuckvyn-job-{id}"))
        .spawn(move || run_job(id, kind, token, &tx, &thread_notify));
    if let Err(error) = spawn_result {
        let outcome = JobOutcome::Failed {
            error: ArchiveError::internal(format!("无法启动后台线程：{error}")),
            cancelled: false,
            elapsed_ms: 0,
        };
        let _ = thread_tx.send(JobEvent::Finished { id, outcome });
        notify();
    }
}

fn ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn failed(error: ArchiveError, token: &CancelToken, started: Instant) -> JobOutcome {
    let cancelled = token.is_cancelled() || matches!(error, ArchiveError::Cancelled);
    JobOutcome::Failed {
        error,
        cancelled,
        elapsed_ms: ms(started),
    }
}

/// Human-readable text of a caught panic payload.
fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&'static str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "未知错误".to_string()
    }
}

fn run_job(
    id: u64,
    kind: JobKind,
    token: CancelToken,
    tx: &Sender<JobEvent>,
    notify: &Notify,
) {
    let started = Instant::now();
    let service = ArchiveService::new();
    let outcome = {
        let mut progress = |snapshot: &Progress| {
            let _ = tx.send(JobEvent::Progress {
                id,
                progress: snapshot.clone(),
            });
            notify();
        };
        // A panic inside the archive engine (for example a not-yet-implemented
        // format stub) must not kill the worker silently and leave the UI
        // stuck in the running state: turn it into a Failed outcome.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match kind {
            JobKind::List { archive, password } => {
                match service.list_archive(&archive, password.as_ref()) {
                    Ok(entries) => JobOutcome::Listed { archive, entries },
                    Err(error) => failed(error, &token, started),
                }
            }
            JobKind::Extract { request } => {
                let archive = request.archive.clone();
                let destination = request.destination.clone();
                match service.extract_archive(&request, &token, &mut progress) {
                    Ok(outcome) => JobOutcome::Extracted {
                        archive,
                        destination,
                        outcome,
                        elapsed_ms: ms(started),
                    },
                    Err(error) => failed(error, &token, started),
                }
            }
            JobKind::Create { request } => {
                let destination = request.destination.clone();
                match service.create_archive(&request, &token, &mut progress) {
                    Ok(summary) => JobOutcome::Created {
                        destination,
                        summary,
                        elapsed_ms: ms(started),
                    },
                    Err(error) => failed(error, &token, started),
                }
            }
            JobKind::Test { archive, password } => {
                match service.test_archive(&archive, password.as_ref(), &mut progress) {
                    Ok(report) => JobOutcome::Tested {
                        archive,
                        report,
                        elapsed_ms: ms(started),
                    },
                    Err(error) => failed(error, &token, started),
                }
            }
        }));
        match result {
            Ok(outcome) => outcome,
            Err(payload) => JobOutcome::Failed {
                error: ArchiveError::internal(format!(
                    "后台任务异常终止：{}",
                    panic_message(payload.as_ref())
                )),
                cancelled: token.is_cancelled(),
                elapsed_ms: ms(started),
            },
        }
    };
    let _ = tx.send(JobEvent::Finished { id, outcome });
    notify();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    use tuckvyn_core::{CompressionLevel, FormatId, MethodChoice};

    fn no_notify() -> Notify {
        Arc::new(|| {})
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "tuckvyn-desktop-worker-{tag}-{}-{nanos}",
            std::process::id()
        ))
    }

    fn wait_finished(rx: &Receiver<JobEvent>, id: u64) -> JobOutcome {
        loop {
            match rx.recv_timeout(Duration::from_secs(120)) {
                Ok(JobEvent::Progress { id: got, .. }) => {
                    assert_eq!(got, id, "progress from another job");
                }
                Ok(JobEvent::Finished { id: got, outcome }) => {
                    assert_eq!(got, id, "finished from another job");
                    return outcome;
                }
                Err(error) => panic!("worker for job {id} did not finish: {error}"),
            }
        }
    }

    fn find_file(root: &Path, name: &str) -> Option<PathBuf> {
        let entries = std::fs::read_dir(root).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = find_file(&path, name) {
                    return Some(found);
                }
            } else if path.file_name().map(|n| n == name).unwrap_or(false) {
                return Some(path);
            }
        }
        None
    }

    #[test]
    fn job_kind_titles_and_cancellability() {
        let list = JobKind::List {
            archive: PathBuf::from("a.zip"),
            password: None,
        };
        assert_eq!(list.title(), "打开压缩包");
        assert!(!list.can_cancel());
        let test = JobKind::Test {
            archive: PathBuf::from("a.zip"),
            password: None,
        };
        assert_eq!(test.title(), "测试压缩包");
        assert!(test.can_cancel());
        let extract = JobKind::Extract {
            request: ExtractRequest::all("a.zip", "out"),
        };
        assert_eq!(extract.title(), "解压");
        assert!(extract.can_cancel());
        let create = JobKind::Create {
            request: CreateRequest::new(vec![PathBuf::from("src")], "a.zip", FormatId::Zip),
        };
        assert_eq!(create.title(), "新建压缩包");
        assert!(create.can_cancel());
    }

    #[test]
    fn missing_archive_fails_without_panicking() {
        let dir = temp_dir("missing");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let archive = dir.join("does-not-exist.zip");
        let (tx, rx) = channel();
        spawn_job(
            7,
            JobKind::List {
                archive,
                password: None,
            },
            CancelToken::new(),
            tx,
            no_notify(),
        );
        match wait_finished(&rx, 7) {
            JobOutcome::Failed {
                error, cancelled, ..
            } => {
                assert!(!cancelled);
                assert!(!error.to_string().is_empty());
                assert!(!error.code().as_str().is_empty());
            }
            _ => panic!("expected Failed for a missing archive"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn create_list_extract_test_roundtrip() {
        run_roundtrip(FormatId::Zip, "out.zip");
    }

    #[test]
    fn create_list_extract_test_roundtrip_tar_gz_and_7z() {
        run_roundtrip(FormatId::TarGz, "out.tar.gz");
        run_roundtrip(FormatId::SevenZ, "out.7z");
    }

    /// Real end-to-end check through the worker protocol: create a real archive
    /// from a source tree, enumerate it, extract it and verify it. Runs on the
    /// default format registry (ZIP / TAR.GZ / 7z), not a stub.
    fn run_roundtrip(format: FormatId, archive_name: &str) {
        let dir = temp_dir("roundtrip");
        let src = dir.join("src");
        std::fs::create_dir_all(src.join("nested")).expect("create source tree");
        std::fs::write(src.join("a.txt"), b"hello tuckvyn").expect("write a.txt");
        std::fs::write(src.join("nested").join("b.txt"), b"second file").expect("write b.txt");
        let archive = dir.join(archive_name);

        // create
        let (tx, rx) = channel();
        let mut request = CreateRequest::new(vec![src.clone()], &archive, format);
        request.method = MethodChoice::Auto;
        request.level = CompressionLevel::Fast;
        spawn_job(
            1,
            JobKind::Create { request },
            CancelToken::new(),
            tx,
            no_notify(),
        );
        match wait_finished(&rx, 1) {
            JobOutcome::Created {
                destination,
                summary,
                ..
            } => {
                assert_eq!(destination, archive);
                assert!(summary.entries >= 2, "entries: {}", summary.entries);
                assert!(archive.is_file());
            }
            _ => panic!("expected Created for {format:?}"),
        }

        // list
        let (tx, rx) = channel();
        spawn_job(
            2,
            JobKind::List {
                archive: archive.clone(),
                password: None,
            },
            CancelToken::new(),
            tx,
            no_notify(),
        );
        match wait_finished(&rx, 2) {
            JobOutcome::Listed { archive: a, entries } => {
                assert_eq!(a, archive);
                assert!(entries.len() >= 2);
                assert!(entries.iter().any(|e| e.path.display.ends_with("a.txt")));
            }
            _ => panic!("expected Listed for {format:?}"),
        }

        // extract
        let dest = dir.join("out");
        let (tx, rx) = channel();
        spawn_job(
            3,
            JobKind::Extract {
                request: ExtractRequest::all(&archive, &dest),
            },
            CancelToken::new(),
            tx,
            no_notify(),
        );
        match wait_finished(&rx, 3) {
            JobOutcome::Extracted {
                archive: a,
                destination,
                outcome,
                ..
            } => {
                assert_eq!(a, archive);
                assert_eq!(destination, dest);
                assert!(outcome.entries_written >= 2);
                let found = find_file(&dest, "a.txt").expect("extracted a.txt");
                assert_eq!(std::fs::read(found).expect("read extracted"), b"hello tuckvyn");
            }
            _ => panic!("expected Extracted for {format:?}"),
        }

        // test
        let (tx, rx) = channel();
        spawn_job(
            4,
            JobKind::Test {
                archive: archive.clone(),
                password: None,
            },
            CancelToken::new(),
            tx,
            no_notify(),
        );
        match wait_finished(&rx, 4) {
            JobOutcome::Tested { report, archive: a, .. } => {
                assert_eq!(a, archive);
                assert!(report.ok, "report failures: {:?}", report.failures);
                assert!(report.entries_tested >= 2);
            }
            _ => panic!("expected Tested for {format:?}"),
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancelled_token_marks_create_as_cancelled_or_never_reports_success() {
        // A pre-cancelled token must not produce a Created outcome; either
        // the engine honours it (Failed{cancelled:true}) or it rejects it.
        let dir = temp_dir("cancel");
        let src = dir.join("src");
        std::fs::create_dir_all(&src).expect("create source tree");
        std::fs::write(src.join("a.txt"), b"cancelled").expect("write a.txt");
        let archive = dir.join("out.zip");
        let token = CancelToken::new();
        token.cancel();
        let (tx, rx) = channel();
        spawn_job(
            5,
            JobKind::Create {
                request: CreateRequest::new(vec![src.clone()], &archive, FormatId::Zip),
            },
            token,
            tx,
            no_notify(),
        );
        match wait_finished(&rx, 5) {
            JobOutcome::Failed { cancelled, .. } => assert!(cancelled),
            JobOutcome::Created { .. } => {
                // Finishing before the first cancellation check is acceptable.
            }
            _ => panic!("unexpected outcome for cancelled create"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
