//! Background workers for the archive browser page. Each operation runs on its
//! own `std::thread` and reports back through an `mpsc` channel, then wakes the
//! UI through a [`Notify`] callback (the cpui waker). No async runtime is
//! involved.
//!
//! A worker never holds the session lock longer than one backend call, and the
//! UI thread never blocks on archive I/O.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use cpui::Bitmap;
use tuckvyn_app::{CancelToken, Phase, Progress};
use tuckvyn_core::{ArchiveError, NameEncoding};

use crate::api::{self, ArchiveEntry, ArchiveSession, ExtractSummary};
use crate::browse::{
    ExtractOutcome, IMAGE_PREVIEW_LIMIT, PreviewKind, TEXT_PREVIEW_LIMIT, decode_text_preview,
    preview_kind,
};
use crate::util::describe_error;
use crate::worker::Notify;

/// The open archive session, shared between the UI and the browser workers.
pub type SharedSession = Arc<Mutex<ArchiveSession>>;

fn lock(session: &SharedSession) -> MutexGuard<'_, ArchiveSession> {
    // A panicking worker must not poison the session for the whole window.
    session
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) {
    let _ = thread::Builder::new().name(name.to_string()).spawn(f);
}

// ---------------------------------------------------------------------------
// Open
// ---------------------------------------------------------------------------

/// Result of opening an archive for browsing.
pub struct OpenResult {
    pub session_id: u64,
    pub path: PathBuf,
    pub result: Result<ArchiveSession, ArchiveError>,
}

/// Open `path` (optionally with a password and a manual name-encoding
/// override) on a worker thread.
pub fn spawn_open(
    session_id: u64,
    path: PathBuf,
    password: Option<String>,
    name_encoding: Option<NameEncoding>,
    tx: Sender<OpenResult>,
    notify: Notify,
) {
    spawn("tuckvyn-browse-open", move || {
        let result = api::browse_open_with_encoding(&path, password.as_deref(), name_encoding);
        let _ = tx.send(OpenResult {
            session_id,
            path,
            result,
        });
        notify();
    });
}

// ---------------------------------------------------------------------------
// List directory
// ---------------------------------------------------------------------------

/// A directory listing request for one session.
pub struct ListRequest {
    pub session_id: u64,
    pub dir: String,
}

/// A finished directory listing.
pub struct ListedDir {
    pub session_id: u64,
    pub dir: String,
    pub result: Result<Vec<ArchiveEntry>, String>,
}

/// List `request.dir` on a worker thread.
pub fn spawn_list(
    session: SharedSession,
    request: ListRequest,
    tx: Sender<ListedDir>,
    notify: Notify,
) {
    spawn("tuckvyn-browse-list", move || {
        let result = lock(&session)
            .list_dir(&request.dir)
            .map_err(|error| describe_error(&error));
        let _ = tx.send(ListedDir {
            session_id: request.session_id,
            dir: request.dir,
            result,
        });
        notify();
    });
}

// ---------------------------------------------------------------------------
// Preview
// ---------------------------------------------------------------------------

/// The previewable payload of one entry.
pub enum PreviewPayload {
    Text(crate::browse::TextPreview),
    Image(Bitmap),
    /// The entry kind has no inline preview; the UI asks to extract first.
    Other,
}

/// A finished preview load.
pub struct PreviewLoaded {
    pub session_id: u64,
    pub preview_id: u64,
    pub path: String,
    pub result: Result<PreviewPayload, String>,
}

/// Load (and decode) the preview of one entry on a worker thread.
pub fn spawn_preview(
    session: SharedSession,
    session_id: u64,
    preview_id: u64,
    path: String,
    size: Option<u64>,
    tx: Sender<PreviewLoaded>,
    notify: Notify,
) {
    spawn("tuckvyn-browse-preview", move || {
        let result = load_preview(&session, &path, size);
        let _ = tx.send(PreviewLoaded {
            session_id,
            preview_id,
            path,
            result,
        });
        notify();
    });
}

fn load_preview(
    session: &SharedSession,
    path: &str,
    size: Option<u64>,
) -> Result<PreviewPayload, String> {
    match preview_kind(path) {
        PreviewKind::Text => {
            let hard_cap_mb = api::MAX_READ_ENTRY_BYTES / (1024 * 1024);
            if size.is_some_and(|size| size > api::MAX_READ_ENTRY_BYTES) {
                return Err(format!(
                    "文本文件过大（超过 {hard_cap_mb} MB），请先提取到本地后查看。"
                ));
            }
            // The backend rejects an entry whose declared size is above the
            // read budget instead of returning a partial read, so ask for the
            // whole entry when the size is known (bounded by the backend's
            // hard cap) and let `decode_text_preview` cut the text down to
            // its 256 KB preview limit.
            let probe_limit = (TEXT_PREVIEW_LIMIT as u64).saturating_add(1);
            let limit = match size {
                Some(size) => size.min(api::MAX_READ_ENTRY_BYTES),
                None => probe_limit,
            };
            let guard = lock(session);
            let bytes = match guard.read_entry(path, limit) {
                Ok(bytes) => bytes,
                // An entry without a declared size may still be longer than
                // the probe; retry once at the backend's hard read cap.
                Err(ArchiveError::LimitExceeded(_)) if size.is_none() => guard
                    .read_entry(path, api::MAX_READ_ENTRY_BYTES)
                    .map_err(|error| match error {
                        ArchiveError::LimitExceeded(_) => {
                            format!("文本文件过大（超过 {hard_cap_mb} MB），请先提取到本地后查看。")
                        }
                        other => describe_error(&other),
                    })?,
                Err(error) => return Err(describe_error(&error)),
            };
            Ok(PreviewPayload::Text(decode_text_preview(&bytes)))
        }
        PreviewKind::Image => {
            if size.is_some_and(|size| size > IMAGE_PREVIEW_LIMIT) {
                return Err(format!(
                    "图片过大（超过 {} MB），请先提取到本地后查看。",
                    IMAGE_PREVIEW_LIMIT / (1024 * 1024)
                ));
            }
            let bytes = lock(session)
                .read_entry(path, IMAGE_PREVIEW_LIMIT.saturating_add(1))
                .map_err(|error| match error {
                    ArchiveError::LimitExceeded(_) => format!(
                        "图片过大（超过 {} MB），请先提取到本地后查看。",
                        IMAGE_PREVIEW_LIMIT / (1024 * 1024)
                    ),
                    other => describe_error(&other),
                })?;
            if bytes.len() as u64 > IMAGE_PREVIEW_LIMIT {
                return Err(format!(
                    "图片过大（超过 {} MB），请先提取到本地后查看。",
                    IMAGE_PREVIEW_LIMIT / (1024 * 1024)
                ));
            }
            let bitmap = decode_image(path, &bytes)?;
            Ok(PreviewPayload::Image(bitmap))
        }
        PreviewKind::Other => Ok(PreviewPayload::Other),
    }
}

fn decode_image(path: &str, bytes: &[u8]) -> Result<Bitmap, String> {
    let ext = path
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" => Bitmap::from_png(bytes).map_err(|error| format!("无法解码 PNG 图片：{error}")),
        "jpg" | "jpeg" => {
            Bitmap::from_jpeg(bytes).map_err(|error| format!("无法解码 JPEG 图片：{error}"))
        }
        _ => Err("不支持的图片格式。".to_string()),
    }
}

// ---------------------------------------------------------------------------
// Extract
// ---------------------------------------------------------------------------

/// Progress or terminal outcome of an extraction job.
pub enum ExtractUpdate {
    Progress(Progress),
    Finished(ExtractOutcome),
}

/// An extraction request: either the whole current listing (`whole == true`)
/// or the explicit `paths` (the selected entry).
pub struct ExtractRequest {
    pub paths: Vec<String>,
    pub dest: PathBuf,
    pub whole: bool,
}

/// Run an extraction job on a worker thread.
pub fn spawn_extract(
    session: SharedSession,
    request: ExtractRequest,
    cancel: CancelToken,
    tx: Sender<ExtractUpdate>,
    notify: Notify,
) {
    spawn("tuckvyn-browse-extract", move || {
        let mut on_progress = |progress: Progress| {
            let _ = tx.send(ExtractUpdate::Progress(progress));
            notify();
        };
        let outcome = run_extract(&session, &request, &cancel, &mut on_progress);
        let _ = tx.send(ExtractUpdate::Finished(outcome));
        notify();
    });
}

fn run_extract(
    session: &SharedSession,
    request: &ExtractRequest,
    cancel: &CancelToken,
    on_progress: &mut dyn FnMut(Progress),
) -> ExtractOutcome {
    if cancel.is_cancelled() {
        return ExtractOutcome::Cancelled;
    }
    let guard = lock(session);
    if request.whole {
        match guard.extract_all_with(&request.dest, cancel, &mut |progress| {
            on_progress(progress.clone())
        }) {
            Ok(summary) => ExtractOutcome::Done(summary),
            Err(ArchiveError::Cancelled) => ExtractOutcome::Cancelled,
            Err(error) => ExtractOutcome::Failed(describe_error(&error)),
        }
    } else {
        let total = request.paths.len() as u64;
        let mut done = 0u64;
        let mut bytes = 0u64;
        let mut failed = 0usize;
        let mut warnings: Vec<String> = Vec::new();
        for path in &request.paths {
            if cancel.is_cancelled() {
                return ExtractOutcome::Cancelled;
            }
            let entry_bytes = Cell::new(0u64);
            let result = guard.extract_entry_with(path, &request.dest, cancel, &mut |progress| {
                entry_bytes.set(progress.bytes_done);
                on_progress(Progress {
                    phase: Some(Phase::Extracting),
                    entries_done: done + progress.entries_done,
                    entries_total: Some(total),
                    bytes_done: bytes + progress.bytes_done,
                    bytes_total: None,
                    current: progress.current.clone().or_else(|| Some(path.clone())),
                });
            });
            match result {
                Ok(()) => {
                    done += 1;
                    bytes += entry_bytes.get();
                }
                Err(ArchiveError::Cancelled) => return ExtractOutcome::Cancelled,
                Err(error) => {
                    failed += 1;
                    warnings.push(format!("{path}：{}", describe_error(&error)));
                }
            }
        }
        if failed > 0 && done == 0 {
            ExtractOutcome::Failed(warnings.join("；"))
        } else {
            ExtractOutcome::Done(ExtractSummary {
                entries_written: done as usize,
                entries_failed: failed,
                entries_skipped: 0,
                bytes_written: bytes,
                warnings,
            })
        }
    }
}

// ---------------------------------------------------------------------------
// Drag-out cache fill (F-05 cache baseline)
// ---------------------------------------------------------------------------

/// Progress or terminal outcome of a drag-out cache fill.
pub enum DragoutUpdate {
    Progress(Progress),
    Finished(Result<DragoutDone, DragoutFailure>),
}

/// A finished drag-out cache fill: the cache task id whose directory now holds
/// the staged payload.
pub struct DragoutDone {
    pub task_id: u64,
}

/// Why a drag-out cache fill did not produce staged files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DragoutFailure {
    Cancelled,
    /// The archive is encrypted and the session has no password yet.
    PasswordRequired,
    Failed(String),
}

/// A drag-out cache fill request: extract `targets` (one file, or a directory
/// followed by its descendants) into `task_dir`.
pub struct DragoutRequest {
    pub task_id: u64,
    pub targets: Vec<String>,
    pub task_dir: PathBuf,
}

/// Fill the drag-out cache on a worker thread.
pub fn spawn_dragout(
    session: SharedSession,
    request: DragoutRequest,
    cancel: CancelToken,
    tx: Sender<DragoutUpdate>,
    notify: Notify,
) {
    spawn("tuckvyn-browse-dragout", move || {
        let mut on_progress = |progress: Progress| {
            let _ = tx.send(DragoutUpdate::Progress(progress));
            notify();
        };
        let outcome = run_dragout(&session, &request, &cancel, &mut on_progress);
        let _ = tx.send(DragoutUpdate::Finished(outcome));
        notify();
    });
}

fn run_dragout(
    session: &SharedSession,
    request: &DragoutRequest,
    cancel: &CancelToken,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<DragoutDone, DragoutFailure> {
    if cancel.is_cancelled() {
        return Err(DragoutFailure::Cancelled);
    }
    let guard = lock(session);
    let total = request.targets.len() as u64;
    let mut done = 0u64;
    let mut bytes = 0u64;
    for target in &request.targets {
        if cancel.is_cancelled() {
            return Err(DragoutFailure::Cancelled);
        }
        let entry_bytes = Cell::new(0u64);
        let result = guard.extract_entry_with(target, &request.task_dir, cancel, &mut |progress| {
            entry_bytes.set(progress.bytes_done);
            on_progress(Progress {
                phase: Some(Phase::Extracting),
                entries_done: done + progress.entries_done,
                entries_total: Some(total),
                bytes_done: bytes + progress.bytes_done,
                bytes_total: None,
                current: progress.current.clone().or_else(|| Some(target.clone())),
            });
        });
        match result {
            Ok(()) => {
                done += 1;
                bytes += entry_bytes.get();
            }
            Err(ArchiveError::Cancelled) => return Err(DragoutFailure::Cancelled),
            Err(ArchiveError::PasswordRequired) => return Err(DragoutFailure::PasswordRequired),
            Err(error) => {
                return Err(DragoutFailure::Failed(format!(
                    "{target}：{}",
                    describe_error(&error)
                )));
            }
        }
    }
    Ok(DragoutDone {
        task_id: request.task_id,
    })
}
