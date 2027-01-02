//! Archive browser page: open (button / file dialog / drag & drop), breadcrumb
//! navigation, entry table (directories first, name / size / packed / modified /
//! encrypted), inline preview (text up to 256 KB, PNG/JPEG images, or a hint to
//! extract first), extraction of the selected entry or all entries with
//! progress and cancel, an error bar, and the encrypted-archive password
//! prompt with retry.
//!
//! All archive work runs on `std::thread` workers (see `browse_worker.rs`) and
//! reports through `mpsc` channels. Rendering only reads state and records
//! [`Action`]s, which are applied after the frame is laid out.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

use cpui::{
    Align, DragEnd, DragOut, Edges, FileDialog, FileDialogOutcome, IconName, Style, TableColumn,
    Ui, Waker,
};
use tuckvyn_app::CancelToken;
use tuckvyn_core::{EncodingSummary, NameEncoding};

#[cfg(test)]
use crate::api;
use crate::browse::{
    BrowserNav, ExtractState, ExtractStatus, PasswordAction, PasswordPrompt, SortKey, TextPreview,
    entry_name, extract_paths, format_unix_time, normalize_dir,
};
use crate::browse_worker::{
    DragoutFailure, DragoutRequest, DragoutUpdate, ExtractRequest, ExtractUpdate, ListRequest,
    ListedDir, OpenResult, PreviewLoaded, PreviewPayload, SharedSession, spawn_dragout,
    spawn_extract, spawn_list, spawn_open, spawn_preview,
};
use crate::dragout::{self, DragoutCache};
use crate::util::{
    OPEN_ARCHIVE_EXTENSIONS, default_extract_dest, describe_error, display_path, file_name_of,
    format_label, format_size, format_size_opt, is_password_error,
};
use crate::worker::Notify;

/// Dialog key for the browse password prompt.
const DLG_BROWSE_PASSWORD: &str = "tuckvyn.browse.password";
/// File-dialog key for "打开归档…" on the browse page.
const FD_BROWSE_OPEN: &str = "tuckvyn.fd.browse.open";
/// Manual name-encoding choices offered by the browser header (`auto` keeps
/// automatic detection). Switching only recomputes display names; the archive
/// bytes are never touched.
const ENCODING_OPTIONS: [(&str, &str); 8] = [
    ("auto", "自动检测"),
    ("utf-8", "UTF-8"),
    ("cp437", "CP437"),
    ("gbk", "GBK"),
    ("gb18030", "GB18030"),
    ("big5", "Big5"),
    ("shift_jis", "Shift_JIS"),
    ("euc-kr", "EUC-KR"),
];

/// Human-readable encoding line: `编码: <name>（<source>）`.
fn encoding_text(summary: Option<EncodingSummary>) -> String {
    let Some(summary) = summary else {
        return "编码: 未知".to_string();
    };
    let source = match summary.source.label() {
        "flag" => "标志".to_string(),
        "utf8" => "UTF-8".to_string(),
        "automatic" => match summary.confidence() {
            Some(confidence) => format!("自动 {confidence}%"),
            None => "自动".to_string(),
        },
        "manual" => "手动".to_string(),
        "fallback" => "默认".to_string(),
        other => other.to_string(),
    };
    format!("编码: {}（{}）", summary.encoding.name(), source)
}

/// Label of one [`ENCODING_OPTIONS`] choice.
fn encoding_choice_label(choice: &str) -> &'static str {
    ENCODING_OPTIONS
        .iter()
        .find(|(value, _)| *value == choice)
        .map(|(_, label)| *label)
        .unwrap_or("自动检测")
}

/// What the preview area currently shows.
enum PreviewState {
    None,
    Loading {
        path: String,
    },
    Text {
        path: String,
        preview: TextPreview,
    },
    Image {
        path: String,
        bitmap: cpui::Bitmap,
    },
    /// Not previewable inline: the UI asks to extract first.
    Other {
        path: String,
    },
    Error {
        path: String,
        message: String,
    },
}

/// UI actions collected while rendering and applied after the frame.
enum Action {
    Open(PathBuf),
    List(String),
    Select(Option<String>),
    Preview(String),
    ClearPreview,
    Sort(SortKey),
    Encoding(&'static str),
    Extract { whole: bool },
    CancelExtract,
    CancelDragout,
    ClearDragoutCache,
    DragEnded(DragEnd),
    SubmitPassword,
    CancelPassword,
    DismissError,
}

/// Where the drag-out cache baseline for the selected entry stands (F-05).
#[derive(Debug, Clone, Default)]
pub(crate) enum DragoutStage {
    /// Nothing selected (or the selection was cleared): no drag is possible.
    #[default]
    Idle,
    /// The selected entry (or directory tree) is being extracted into the
    /// cache directory by the drag-out worker.
    Staging {
        target: String,
        task_id: u64,
        paths: Vec<String>,
        done: usize,
        bytes: u64,
    },
    /// The payload is on disk in the cache: the selected row can now be
    /// dragged out with real filesystem paths.
    Ready {
        target: String,
        task_id: u64,
        paths: Vec<String>,
        bytes: u64,
    },
}

/// State of the archive browser page.
pub struct BrowsePage {
    // Channels to the background workers.
    open_rx: Option<Receiver<OpenResult>>,
    list_rx: Option<Receiver<ListedDir>>,
    preview_rx: Option<Receiver<PreviewLoaded>>,
    extract_rx: Option<Receiver<ExtractUpdate>>,
    dragout_rx: Option<Receiver<DragoutUpdate>>,

    // Open session.
    session: Option<SharedSession>,
    session_id: u64,
    archive_path: Option<PathBuf>,
    archive_name: String,
    format_text: String,
    /// Archive-level name encoding summary shown in the header.
    encoding_text: String,
    /// Encoding select value (`auto` or a `NameEncoding::from_label` label).
    encoding_choice: &'static str,
    entry_count: usize,
    opening: bool,
    pending_open_path: Option<PathBuf>,

    // Navigation.
    nav: BrowserNav,
    sort_key: SortKey,
    pending_list: Option<(u64, String)>,

    // Preview.
    preview: PreviewState,
    preview_id: u64,
    pending_preview: Option<(u64, u64, String)>,

    // Extraction.
    extract: Option<ExtractState>,
    extract_cancel: Option<CancelToken>,

    // Drag-out cache (F-05 cache baseline).
    dragout_cache: DragoutCache,
    dragout_cancel: Option<CancelToken>,
    dragout: DragoutStage,
    dragout_message: Option<String>,
    /// Selected path to stage again once an encrypted archive was unlocked.
    resume_dragout_path: Option<String>,

    // Password prompt.
    password: PasswordPrompt,

    // Feedback.
    error: Option<String>,
    status: String,
    last_result: String,

    /// Waker used to repaint after a worker message (set on every frame).
    waker: Option<Waker>,
}

/// Startup cleanup of the drag-out cache root, performed at most once per
/// process (the first [`BrowsePage::new`]).
fn sweep_stale_dragout_once(root: &Path) {
    static SWEEP_ONCE: std::sync::Once = std::sync::Once::new();
    SWEEP_ONCE.call_once(|| {
        let _ = DragoutCache::sweep(root);
    });
}

impl BrowsePage {
    pub fn new() -> Self {
        // Startup cleanup (F-05): remove staged drag-out payloads left behind
        // by a crashed or killed previous run before creating the new cache.
        // Runs once per process so a second page in the same process (tests)
        // never sweeps a payload that is still staged.
        let dragout_root = dragout::default_root();
        sweep_stale_dragout_once(&dragout_root);
        Self {
            open_rx: None,
            list_rx: None,
            preview_rx: None,
            extract_rx: None,
            dragout_rx: None,
            session: None,
            session_id: 0,
            archive_path: None,
            archive_name: String::new(),
            format_text: String::new(),
            encoding_text: String::new(),
            encoding_choice: "auto",
            entry_count: 0,
            opening: false,
            pending_open_path: None,
            nav: BrowserNav::new(),
            sort_key: SortKey::Name,
            pending_list: None,
            preview: PreviewState::None,
            preview_id: 0,
            pending_preview: None,
            extract: None,
            extract_cancel: None,
            dragout_cache: DragoutCache::new(dragout_root, dragout::DEFAULT_QUOTA_MB),
            dragout_cancel: None,
            dragout: DragoutStage::Idle,
            dragout_message: None,
            resume_dragout_path: None,
            password: PasswordPrompt::default(),
            error: None,
            status: "点击“打开归档…”选择归档，或把归档文件拖入窗口。".to_string(),
            last_result: String::new(),
            waker: None,
        }
    }

    fn notify(&self) -> Notify {
        match &self.waker {
            Some(waker) => {
                let waker = waker.clone();
                Arc::new(move || waker.wake())
            }
            None => Arc::new(|| {}),
        }
    }

    /// Open an archive for browsing (from drag & drop or the file dialog).
    pub fn open(&mut self, path: PathBuf, waker: &Waker) {
        self.waker = Some(waker.clone());
        self.open_internal(path);
    }

    pub(crate) fn open_internal(&mut self, path: PathBuf) {
        self.session_id = self.session_id.wrapping_add(1).max(1);
        if let Some(token) = self.extract_cancel.take() {
            token.cancel();
        }
        self.clear_dragout(true);
        self.resume_dragout_path = None;
        self.extract_rx = None;
        self.list_rx = None;
        self.preview_rx = None;
        self.open_rx = None;
        self.pending_list = None;
        self.pending_preview = None;
        self.session = None;
        self.archive_path = Some(path.clone());
        self.archive_name = file_name_of(&path);
        self.format_text.clear();
        self.encoding_text.clear();
        self.encoding_choice = "auto";
        self.entry_count = 0;
        self.nav = BrowserNav::new();
        self.preview = PreviewState::None;
        self.extract = None;
        self.error = None;
        self.last_result.clear();
        self.opening = true;
        self.pending_open_path = Some(path.clone());
        self.password.open(self.archive_name.clone());
        self.password.visible = false;
        self.status = format!("正在打开 {}…", self.archive_name);
        let (tx, rx) = mpsc::channel();
        self.open_rx = Some(rx);
        spawn_open(self.session_id, path, None, None, tx, self.notify());
    }

    /// True while an open or directory listing request is still in flight.
    #[cfg(test)]
    pub(crate) fn is_loading(&self) -> bool {
        self.opening || self.pending_list.is_some()
    }

    /// True while a preview request is still in flight.
    #[cfg(test)]
    pub(crate) fn is_preview_loading(&self) -> bool {
        matches!(self.preview, PreviewState::Loading { .. })
    }

    /// Entries of the directory currently shown (empty while loading).
    #[cfg(test)]
    pub(crate) fn listed_entries(&self) -> &[api::ArchiveEntry] {
        &self.nav.entries
    }

    /// Drain every worker channel; safe to call from `update()` and `ui()`.
    pub fn drain(&mut self) {
        self.drain_open();
        self.drain_list();
        self.drain_preview();
        self.drain_extract();
        self.drain_dragout();
    }

    fn drain_open(&mut self) {
        let received = self.open_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        let Some(result) = received else {
            return;
        };
        self.open_rx = None;
        self.apply_open(result);
    }

    fn apply_open(&mut self, result: OpenResult) {
        if result.session_id != self.session_id {
            return;
        }
        self.opening = false;
        match result.result {
            Ok(session) => {
                self.password.success();
                self.pending_open_path = None;
                self.error = None;
                self.archive_name = file_name_of(&result.path);
                self.archive_path = Some(result.path);
                self.format_text = format_label(session.format()).to_string();
                self.encoding_text = encoding_text(session.encoding());
                self.entry_count = session.entries().len();
                self.session = Some(Arc::new(Mutex::new(session)));
                self.nav = BrowserNav::new();
                self.preview = PreviewState::None;
                self.extract = None;
                self.clear_dragout(true);
                self.last_result.clear();
                self.request_list("");
                self.status = format!(
                    "已打开 {}（{}，{} 个条目）。",
                    self.archive_name, self.format_text, self.entry_count
                );
            }
            Err(error) => {
                let message = describe_error(&error);
                if is_password_error(&error) {
                    self.password.fail(message);
                    self.status = format!("{} 需要密码，请输入密码后重试。", self.archive_name);
                } else {
                    self.password.close();
                    self.pending_open_path = None;
                    self.resume_dragout_path = None;
                    self.error = Some(format!("打开归档失败：{message}"));
                    self.status = format!("无法打开 {}。", self.archive_name);
                }
            }
        }
    }

    fn submit_password(&mut self, password: String) {
        let Some(path) = self.pending_open_path.clone() else {
            return;
        };
        self.session_id = self.session_id.wrapping_add(1).max(1);
        self.opening = true;
        self.password.input.clear();
        self.password.error = None;
        self.status = "正在验证密码…".to_string();
        let (tx, rx) = mpsc::channel();
        self.open_rx = Some(rx);
        let name_encoding = self.pending_encoding();
        spawn_open(
            self.session_id,
            path,
            Some(password),
            name_encoding,
            tx,
            self.notify(),
        );
    }

    fn cancel_password(&mut self) {
        self.password.cancel();
        self.pending_open_path = None;
        self.resume_dragout_path = None;
        self.opening = false;
        // Invalidate any in-flight open attempt so its result is ignored.
        self.session_id = self.session_id.wrapping_add(1).max(1);
        self.open_rx = None;
        self.status = "已取消输入密码。".to_string();
    }

    /// Manual encoding currently selected in the header (`None` = automatic).
    fn pending_encoding(&self) -> Option<NameEncoding> {
        if self.encoding_choice == "auto" {
            None
        } else {
            NameEncoding::from_label(self.encoding_choice)
        }
    }

    /// Reopen the current archive with another name encoding. Only the
    /// display names change; the archive bytes are never modified. Encrypted
    /// archives prompt for a password again, keeping the chosen encoding.
    fn reopen_with_encoding(&mut self, choice: &'static str) {
        let Some(path) = self.archive_path.clone() else {
            return;
        };
        let name_encoding = if choice == "auto" {
            None
        } else {
            match NameEncoding::from_label(choice) {
                Some(encoding) => Some(encoding),
                None => return,
            }
        };
        self.encoding_choice = choice;
        self.session_id = self.session_id.wrapping_add(1).max(1);
        if let Some(token) = self.extract_cancel.take() {
            token.cancel();
        }
        self.extract_rx = None;
        self.list_rx = None;
        self.preview_rx = None;
        self.pending_list = None;
        self.pending_preview = None;
        self.preview = PreviewState::None;
        self.extract = None;
        self.opening = true;
        self.pending_open_path = Some(path.clone());
        self.password.open(self.archive_name.clone());
        self.password.visible = false;
        self.error = None;
        self.status = format!("正在以 {} 重新读取归档…", encoding_choice_label(choice));
        let (tx, rx) = mpsc::channel();
        self.open_rx = Some(rx);
        spawn_open(
            self.session_id,
            path,
            None,
            name_encoding,
            tx,
            self.notify(),
        );
    }

    pub(crate) fn request_list(&mut self, dir: &str) {
        let Some(session) = self.session.clone() else {
            return;
        };
        // Changing directory clears the selection: drop the staged drag-out payload.
        self.clear_dragout(true);
        let dir = normalize_dir(dir);
        self.nav.go_dir(&dir);
        self.pending_list = Some((self.session_id, dir.clone()));
        self.preview = PreviewState::None;
        self.pending_preview = None;
        self.preview_rx = None;
        let (tx, rx) = mpsc::channel();
        self.list_rx = Some(rx);
        self.status = format!("正在读取目录：{}…", dir_label(&dir));
        spawn_list(
            session,
            ListRequest {
                session_id: self.session_id,
                dir,
            },
            tx,
            self.notify(),
        );
    }

    fn drain_list(&mut self) {
        let received = self.list_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        let Some(listed) = received else {
            return;
        };
        self.list_rx = None;
        let Some((session_id, dir)) = self.pending_list.take() else {
            return;
        };
        if listed.session_id != self.session_id
            || session_id != self.session_id
            || listed.dir != dir
        {
            return;
        }
        match listed.result {
            Ok(entries) => {
                let count = entries.len();
                self.nav.go_dir(&dir);
                self.nav.set_entries(entries, self.sort_key);
                self.status = format!("{}：{count} 项", dir_label(&dir));
                if let Some(path) = self.resume_dragout_path.take() {
                    // The archive was just unlocked with a password: stage the
                    // entry the user wanted to drag out before the prompt.
                    if self.nav.entries.iter().any(|entry| entry.path == path) {
                        self.prepare_dragout(&path);
                    } else {
                        self.status =
                            format!("已解锁 {}；请重新选中要拖出的条目。", self.archive_name);
                    }
                }
            }
            Err(message) => {
                self.error = Some(format!("读取目录失败：{message}"));
                self.status = format!("读取目录失败：{}", dir_label(&dir));
            }
        }
    }

    pub(crate) fn request_preview(&mut self, path: &str) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let size = self
            .nav
            .entries
            .iter()
            .find(|entry| entry.path == path)
            .and_then(|entry| entry.size);
        self.preview_id = self.preview_id.wrapping_add(1).max(1);
        let preview_id = self.preview_id;
        self.pending_preview = Some((self.session_id, preview_id, path.to_string()));
        self.preview = PreviewState::Loading {
            path: path.to_string(),
        };
        let (tx, rx) = mpsc::channel();
        self.preview_rx = Some(rx);
        spawn_preview(
            session,
            self.session_id,
            preview_id,
            path.to_string(),
            size,
            tx,
            self.notify(),
        );
    }

    fn drain_preview(&mut self) {
        let received = self.preview_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        let Some(loaded) = received else {
            return;
        };
        self.preview_rx = None;
        if loaded.session_id != self.session_id {
            return;
        }
        let Some((session_id, preview_id, path)) = self.pending_preview.clone() else {
            return;
        };
        if session_id != self.session_id || preview_id != loaded.preview_id || path != loaded.path {
            return;
        }
        self.pending_preview = None;
        self.preview = match loaded.result {
            Ok(PreviewPayload::Text(preview)) => PreviewState::Text {
                path: loaded.path,
                preview,
            },
            Ok(PreviewPayload::Image(bitmap)) => PreviewState::Image {
                path: loaded.path,
                bitmap,
            },
            Ok(PreviewPayload::Other) => PreviewState::Other { path: loaded.path },
            Err(message) => PreviewState::Error {
                path: loaded.path,
                message,
            },
        };
    }

    fn start_extract(&mut self, whole: bool, base_dir: &Path) {
        if self
            .extract
            .as_ref()
            .is_some_and(|state| state.is_running())
        {
            self.error = Some("已有提取任务正在进行，请等待完成或取消。".to_string());
            return;
        }
        let Some(session) = self.session.clone() else {
            self.error = Some("请先打开一个归档。".to_string());
            return;
        };
        let Some(archive_path) = self.archive_path.clone() else {
            return;
        };
        let selected = self.nav.selected.clone();
        let paths = extract_paths(&self.nav.entries, selected.as_deref(), whole);
        if paths.is_empty() {
            self.error = Some(if whole {
                "当前目录没有可提取的文件。".to_string()
            } else {
                "请先选中一个文件（目录不能直接提取）。".to_string()
            });
            return;
        }
        let dest = default_extract_dest(&archive_path, base_dir);
        let label = if whole {
            format!("提取全部（{} 项）", paths.len())
        } else {
            format!("提取选中：{}", entry_name(&paths[0]))
        };
        let cancel = CancelToken::new();
        self.extract_cancel = Some(cancel.clone());
        let (tx, rx) = mpsc::channel();
        self.extract_rx = Some(rx);
        self.extract = Some(ExtractState::new(label.clone()));
        self.error = None;
        self.last_result.clear();
        self.status = format!("{label} → {}", display_path(&dest));
        spawn_extract(
            session,
            ExtractRequest { paths, dest, whole },
            cancel,
            tx,
            self.notify(),
        );
    }

    fn cancel_extract(&mut self) {
        if let Some(token) = self.extract_cancel.take() {
            token.cancel();
        }
        if let Some(state) = self.extract.as_mut()
            && state.request_cancel()
        {
            let text = state.summary_text();
            self.last_result = text.clone();
            self.status = text;
        }
        self.extract_rx = None;
    }

    fn drain_extract(&mut self) {
        let mut updates = Vec::new();
        if let Some(rx) = self.extract_rx.as_ref() {
            while let Ok(update) = rx.try_recv() {
                updates.push(update);
            }
        }
        let mut finished = false;
        for update in updates {
            match update {
                ExtractUpdate::Progress(progress) => {
                    if let Some(state) = self.extract.as_mut() {
                        state.apply_progress(progress);
                    }
                }
                ExtractUpdate::Finished(outcome) => {
                    if let Some(state) = self.extract.as_mut()
                        && state.apply_outcome(outcome)
                    {
                        let text = state.summary_text();
                        let failed = matches!(&state.status, ExtractStatus::Failed(_));
                        self.last_result = text.clone();
                        self.status = text.clone();
                        if failed {
                            self.error = Some(text);
                        }
                        finished = true;
                    }
                }
            }
        }
        if finished {
            self.extract_rx = None;
            self.extract_cancel = None;
        }
    }

    // -----------------------------------------------------------------------
    // Drag-out cache (F-05 cache baseline)
    // -----------------------------------------------------------------------

    /// The drag-out cache, for tests and cache accounting.
    #[cfg(test)]
    pub(crate) fn dragout_cache(&self) -> &DragoutCache {
        &self.dragout_cache
    }

    /// Change the drag-out cache quota in MiB (clamped to 256 MiB – 8 GiB);
    /// least-recently-used tasks are evicted when the cache no longer fits.
    pub fn set_drag_quota_mb(&mut self, quota_mb: u64) {
        self.dragout_cache.set_quota_mb(quota_mb);
        let task_id = match &self.dragout {
            DragoutStage::Staging { task_id, .. } | DragoutStage::Ready { task_id, .. } => {
                Some(*task_id)
            }
            DragoutStage::Idle => None,
        };
        if let Some(task_id) = task_id
            && !self.dragout_cache.contains(task_id)
        {
            // The shrinking quota evicted the staged payload.
            self.clear_dragout(true);
            self.status = "拖出缓存上限已调小，已缓存的拖出内容已被清理。".to_string();
        }
    }

    /// Stop staging, cancel the worker and remove the staged cache directory.
    fn clear_dragout(&mut self, clear_message: bool) {
        if let Some(token) = self.dragout_cancel.take() {
            token.cancel();
        }
        self.dragout_rx = None;
        let task_id = match &self.dragout {
            DragoutStage::Staging { task_id, .. } | DragoutStage::Ready { task_id, .. } => {
                Some(*task_id)
            }
            DragoutStage::Idle => None,
        };
        if let Some(task_id) = task_id {
            self.dragout_cache.discard_task(task_id);
        }
        self.dragout = DragoutStage::Idle;
        if clear_message {
            self.dragout_message = None;
        }
    }

    /// Start staging `path` (a file, or a directory with its whole tree) into
    /// the bounded drag-out cache so the row can be dragged out with real
    /// paths. Encrypted archives are unlocked first: the password prompt opens
    /// before any drag can start, never in the middle of a drag gesture.
    pub(crate) fn prepare_dragout(&mut self, path: &str) {
        self.clear_dragout(true);
        let Some(session) = self.session.clone() else {
            return;
        };
        let entries = {
            let Ok(guard) = session.lock() else {
                self.dragout_message = Some("无法准备拖出：归档会话不可用。".to_string());
                return;
            };
            if guard.is_encrypted() && !guard.has_password() {
                self.resume_dragout_path = Some(path.to_string());
                // The password dialog submits through the same open path as a
                // locked archive: point it at the archive already being browsed.
                self.pending_open_path = self.archive_path.clone();
                self.status = format!("{} 已加密，请先输入密码解锁后再拖出。", self.archive_name);
                self.password.open(self.archive_name.clone());
                self.password.visible = true;
                return;
            }
            guard.entries().to_vec()
        };
        let targets = dragout::drag_entries(&entries, path);
        if targets.is_empty() {
            self.dragout_message = Some(format!("无法拖出：归档里找不到 {}。", entry_name(path)));
            return;
        }
        let declared = dragout::declared_bytes(&entries, &targets);
        let task = match self
            .dragout_cache
            .prepare_task(self.session_id, declared.unwrap_or(0))
        {
            Ok(task) => task,
            Err(error) => {
                let message = format!("无法拖出 {}：{error}", entry_name(path));
                self.dragout_message = Some(message.clone());
                self.status = message;
                return;
            }
        };
        let task_id = task.id;
        let task_dir = task.dir.clone();
        self.dragout = DragoutStage::Staging {
            target: path.to_string(),
            task_id,
            paths: targets.clone(),
            done: 0,
            bytes: declared.unwrap_or(0),
        };
        self.dragout_message = None;
        self.status = format!("正在准备拖出缓存：{}…", entry_name(path));
        let cancel = CancelToken::new();
        self.dragout_cancel = Some(cancel.clone());
        let (tx, rx) = mpsc::channel();
        self.dragout_rx = Some(rx);
        spawn_dragout(
            session,
            DragoutRequest {
                task_id,
                targets,
                task_dir,
            },
            cancel,
            tx,
            self.notify(),
        );
    }

    fn cancel_dragout(&mut self) {
        let had_payload = !matches!(self.dragout, DragoutStage::Idle);
        self.clear_dragout(true);
        if had_payload {
            self.status = "已取消拖出，缓存已清理。".to_string();
        }
    }

    fn clear_dragout_cache(&mut self) {
        if let Some(token) = self.dragout_cancel.take() {
            token.cancel();
        }
        self.dragout_rx = None;
        self.dragout = DragoutStage::Idle;
        self.dragout_message = None;
        let removed = self.dragout_cache.clear();
        self.status = format!("已清理拖出缓存（{removed} 项）。");
    }

    fn drain_dragout(&mut self) {
        let mut updates = Vec::new();
        if let Some(rx) = self.dragout_rx.as_ref() {
            while let Ok(update) = rx.try_recv() {
                updates.push(update);
            }
        }
        let mut finished = false;
        for update in updates {
            match update {
                DragoutUpdate::Progress(progress) => {
                    if let DragoutStage::Staging { done, bytes, .. } = &mut self.dragout {
                        *done = progress.entries_done as usize;
                        if progress.bytes_done > *bytes {
                            *bytes = progress.bytes_done;
                        }
                    }
                }
                DragoutUpdate::Finished(result) => {
                    finished = true;
                    match result {
                        Ok(done) => {
                            let staging = match &self.dragout {
                                DragoutStage::Staging {
                                    target,
                                    task_id,
                                    paths,
                                    ..
                                } if *task_id == done.task_id => {
                                    Some((target.clone(), *task_id, paths.clone()))
                                }
                                _ => None,
                            };
                            let Some((target, task_id, paths)) = staging else {
                                continue;
                            };
                            let Some(dir) =
                                self.dragout_cache.dir_of(task_id).map(Path::to_path_buf)
                            else {
                                self.dragout = DragoutStage::Idle;
                                self.dragout_message = Some(format!(
                                    "无法拖出 {}：缓存任务已被清理。",
                                    entry_name(&target)
                                ));
                                continue;
                            };
                            let actual = dragout::dir_size(&dir);
                            match self.dragout_cache.commit_task(task_id, actual) {
                                Ok(()) => {
                                    let count = paths.len();
                                    self.dragout = DragoutStage::Ready {
                                        target: target.clone(),
                                        task_id,
                                        paths,
                                        bytes: actual,
                                    };
                                    self.dragout_message = None;
                                    self.status = format!(
                                        "已准备好拖出 {}（{} 项，{}）：把选中的行拖到资源管理器即可复制。",
                                        entry_name(&target),
                                        count,
                                        format_size(actual)
                                    );
                                }
                                Err(error) => {
                                    self.dragout_cache.discard_task(task_id);
                                    self.dragout = DragoutStage::Idle;
                                    let message =
                                        format!("无法拖出 {}：{error}", entry_name(&target));
                                    self.dragout_message = Some(message.clone());
                                    self.status = message;
                                }
                            }
                        }
                        Err(failure) => {
                            let staging = match &self.dragout {
                                DragoutStage::Staging {
                                    target, task_id, ..
                                } => Some((target.clone(), *task_id)),
                                _ => None,
                            };
                            let Some((target, task_id)) = staging else {
                                continue;
                            };
                            self.dragout_cache.discard_task(task_id);
                            self.dragout = DragoutStage::Idle;
                            match failure {
                                DragoutFailure::Cancelled => {
                                    self.dragout_message = None;
                                    self.status = "已取消拖出，缓存已清理。".to_string();
                                }
                                DragoutFailure::PasswordRequired => {
                                    // The archive is encrypted after all: ask for
                                    // the password first, then stage again.
                                    self.resume_dragout_path = Some(target.clone());
                                    self.pending_open_path = self.archive_path.clone();
                                    self.password.open(self.archive_name.clone());
                                    self.password.visible = true;
                                    self.status = format!(
                                        "{} 已加密，请先输入密码解锁后再拖出。",
                                        self.archive_name
                                    );
                                }
                                DragoutFailure::Failed(message) => {
                                    let message =
                                        format!("无法拖出 {}：{message}", entry_name(&target));
                                    self.dragout_message = Some(message.clone());
                                    self.status = message;
                                }
                            }
                        }
                    }
                }
            }
        }
        if finished {
            self.dragout_rx = None;
            self.dragout_cancel = None;
        }
    }

    /// Real filesystem paths to hand to `DragOut::files` when `path`'s row is
    /// dragged: the staged top-level path (a directory arrives with its tree)
    /// when the row is the ready target. `None` means the row is not draggable
    /// yet (nothing selected, still staging, or over quota).
    pub(crate) fn drag_payload_for(&self, path: &str) -> Option<Vec<PathBuf>> {
        let DragoutStage::Ready {
            target, task_id, ..
        } = &self.dragout
        else {
            return None;
        };
        if target != path {
            return None;
        }
        let dir = self.dragout_cache.dir_of(*task_id)?;
        let cached = dragout::cached_path(dir, target);
        if cached.exists() {
            Some(vec![cached])
        } else {
            None
        }
    }

    fn apply_action(&mut self, action: Action, base_dir: &Path) {
        match action {
            Action::Open(path) => self.open_internal(path),
            Action::List(dir) => {
                self.resume_dragout_path = None;
                self.request_list(&dir);
            }
            Action::Select(path) => {
                self.nav.selected = path.clone();
                match path {
                    Some(path) => self.prepare_dragout(&path),
                    None => self.clear_dragout(true),
                }
            }
            Action::Preview(path) => self.request_preview(&path),
            Action::ClearPreview => {
                self.preview = PreviewState::None;
                self.pending_preview = None;
                self.preview_rx = None;
            }
            Action::Sort(key) => {
                self.sort_key = key;
                self.nav.resort(key);
            }
            Action::Encoding(choice) => {
                if choice != self.encoding_choice {
                    self.reopen_with_encoding(choice);
                }
            }
            Action::Extract { whole } => self.start_extract(whole, base_dir),
            Action::CancelExtract => self.cancel_extract(),
            Action::CancelDragout => self.cancel_dragout(),
            Action::ClearDragoutCache => self.clear_dragout_cache(),
            Action::DragEnded(end) => match end {
                DragEnd::Dropped => {
                    if let DragoutStage::Ready {
                        target, task_id, ..
                    } = &self.dragout
                    {
                        let target = target.clone();
                        let task_id = *task_id;
                        self.dragout_cache.touch(task_id);
                        let dir = self
                            .dragout_cache
                            .dir_of(task_id)
                            .map(display_path)
                            .unwrap_or_default();
                        self.status =
                            format!("已拖出 {}（缓存路径：{dir}）。", entry_name(&target));
                        self.last_result =
                            format!("已拖出 {}，目标程序已接收副本。", entry_name(&target));
                    }
                }
                DragEnd::Cancelled => {
                    self.status = "已取消拖出（没有程序接收）；缓存已保留，可再次拖动选中的行，或点击“取消拖出”清理。"
                        .to_string();
                }
                _ => {}
            },
            Action::SubmitPassword => match self.password.submit() {
                PasswordAction::Submit(password) => self.submit_password(password),
                PasswordAction::Stay => {}
                PasswordAction::Cancel => self.cancel_password(),
            },
            Action::CancelPassword => self.cancel_password(),
            Action::DismissError => self.error = None,
        }
    }

    // -----------------------------------------------------------------------
    // Rendering
    // -----------------------------------------------------------------------

    /// Render the page content inside the main column.
    pub fn ui(&mut self, ui: &mut Ui<'_>, base_dir: &Path) {
        self.waker = Some(ui.waker());
        self.drain();
        let mut actions: Vec<Action> = Vec::new();

        // File-dialog outcome for "打开归档…".
        if let Some(outcome) = ui.file_dialog_outcome(FD_BROWSE_OPEN) {
            match outcome {
                FileDialogOutcome::Chosen(paths) => {
                    if let Some(path) = paths.first() {
                        actions.push(Action::Open(path.clone()));
                    }
                }
                FileDialogOutcome::Cancelled => {}
                _ => {
                    self.error = Some("当前系统无法显示文件选择对话框。".to_string());
                }
            }
        }

        let sort_options = SortKey::ALL.map(|key| (key, key.label()));
        let dest_text = self
            .archive_path
            .as_ref()
            .map(|path| display_path(&default_extract_dest(path, base_dir)));

        ui.scroll().w_fill().h_fill().children(|ui| {
            if self.opening {
                ui.container(Style::row().w_fill().gap(8.0).items_center())
                    .children(|ui| {
                        ui.spinner();
                        ui.text("正在打开归档…").text_sm();
                    });
            }

            // Error bar.
            if let Some(error) = self.error.clone() {
                let theme = ui.theme();
                ui.container(
                    Style::row()
                        .w_fill()
                        .gap(8.0)
                        .items_center()
                        .px(12.0)
                        .py(8.0)
                        .bg(theme.surface)
                        .border(1, theme.border)
                        .rounded(theme.radius),
                )
                .children(|ui| {
                    ui.icon(IconName::Warning)
                        .size(16.0)
                        .text_color(theme.danger);
                    ui.text(error).text_sm();
                    ui.spacer();
                    if ui.button("关闭").small().ghost().clicked() {
                        actions.push(Action::DismissError);
                    }
                });
            }

            // Empty state.
            if self.session.is_none() {
                if !self.opening {
                    ui.container(
                        Style::column()
                            .w_fill()
                            .h(460.0)
                            .gap(8.0)
                            .items_center()
                            .justify_center(),
                    )
                    .children(|ui| {
                        ui.empty("尚未打开归档")
                            .icon(IconName::FileArchive)
                            .description("点击下方按钮选择文件，或把归档文件拖入窗口。")
                            .children(|ui| {
                                if ui.button("打开归档…").primary().clicked() {
                                    let dialog = FileDialog::open_file()
                                        .title("打开归档以浏览")
                                        .filter("压缩包", OPEN_ARCHIVE_EXTENSIONS);
                                    ui.show_file_dialog(FD_BROWSE_OPEN, dialog);
                                }
                            });
                    });
                }
            } else {
                // Toolbar row: open another archive + where it lives.
                ui.container(Style::row().w_fill().gap(8.0).items_center())
                    .children(|ui| {
                        if ui.button("打开归档…").outline().clicked() {
                            let dialog = FileDialog::open_file()
                                .title("打开归档以浏览")
                                .filter("压缩包", OPEN_ARCHIVE_EXTENSIONS);
                            ui.show_file_dialog(FD_BROWSE_OPEN, dialog);
                        }
                        if let Some(path) = self.archive_path.as_ref() {
                            ui.text(display_path(path)).text_sm().muted().truncate();
                        }
                    });

                // Info line with the name encoding and a manual override.
                ui.container(Style::row().w_fill().gap(8.0).items_center())
                    .children(|ui| {
                        ui.text(format!(
                            "{} · {} · {} 个条目 · {}",
                            self.archive_name,
                            self.format_text,
                            self.entry_count,
                            self.encoding_text
                        ))
                        .text_sm()
                        .muted();
                        ui.spacer();
                        ui.text("编码").text_sm().muted();
                        let mut encoding_choice = self.encoding_choice;
                        if ui.select(&mut encoding_choice, &ENCODING_OPTIONS).changed() {
                            actions.push(Action::Encoding(encoding_choice));
                        }
                    });

                // Breadcrumb + up + sort.
                let crumbs = self.nav.breadcrumbs();
                let pending = self.pending_list.is_some();
                ui.container(Style::row().w_fill().gap(8.0).items_center())
                    .children(|ui| {
                        let can_up = self.nav.parent().is_some() && !pending;
                        if ui.button("上级").small().disabled(!can_up).clicked()
                            && let Some(parent) = self.nav.parent()
                        {
                            actions.push(Action::List(parent));
                        }
                        ui.breadcrumb().children(|path| {
                            let last_index = crumbs.len().saturating_sub(1);
                            for (index, (label, dir)) in crumbs.iter().enumerate() {
                                if index == last_index && !pending {
                                    path.current(label.as_str());
                                } else if path.item(label.as_str()).clicked() {
                                    actions.push(Action::List(dir.clone()));
                                }
                            }
                        });
                        ui.spacer();
                        ui.text("排序").text_sm().muted();
                        let mut sort_key = self.sort_key;
                        if ui.select(&mut sort_key, &sort_options).changed() {
                            actions.push(Action::Sort(sort_key));
                        }
                    });

                // Entry table.
                let entries = self.nav.entries.clone();
                if pending {
                    ui.container(Style::row().w_fill().gap(8.0).items_center())
                        .children(|ui| {
                            ui.spinner();
                            ui.text("正在读取目录…").text_sm();
                        });
                } else if entries.is_empty() {
                    ui.text("此目录为空。").text_sm().muted();
                } else {
                    let columns = [
                        TableColumn::new("名称").w_fill(),
                        TableColumn::new("大小").w(110).align(Align::End),
                        TableColumn::new("压缩后").w(110).align(Align::End),
                        TableColumn::new("修改时间").w(160),
                        TableColumn::new("加密").w(72).align(Align::Center),
                    ];
                    let previous_selected = self.nav.selected.clone();
                    let mut selected = previous_selected
                        .as_ref()
                        .and_then(|path| entries.iter().position(|entry| &entry.path == path));
                    let drag_targets: Vec<(String, Vec<PathBuf>)> = entries
                        .iter()
                        .filter_map(|entry| {
                            self.drag_payload_for(&entry.path)
                                .map(|paths| (entry.path.clone(), paths))
                        })
                        .collect();
                    let mut drag_end: Option<DragEnd> = None;
                    let response = ui
                        .table(&columns, entries.len())
                        .h(340.0)
                        .selected(&mut selected)
                        .show(|row, index| {
                            if let Some(entry) = entries.get(index) {
                                let name = entry_name(&entry.path);
                                let row_response = row.response();
                                let drag_paths = drag_targets
                                    .iter()
                                    .find(|(target, _)| *target == entry.path)
                                    .map(|(_, paths)| paths.clone());
                                row.cell(|ui| {
                                    if entry.is_dir {
                                        ui.text(format!("{name}/")).truncate();
                                    } else {
                                        ui.text(name).truncate();
                                    }
                                    // Drag-out cache baseline: only the row whose
                                    // payload is staged hands real paths to CPUI.
                                    if let Some(paths) = drag_paths
                                        && let Some(end) =
                                            ui.drag_out(&row_response, || DragOut::files(paths))
                                    {
                                        drag_end = Some(end);
                                    }
                                });
                                row.text(format_size_opt(entry.size)).tabular_nums(true);
                                row.text(format_size_opt(entry.packed_size))
                                    .tabular_nums(true);
                                row.text(format_unix_time(entry.modified));
                                if entry.is_dir {
                                    row.text("—");
                                } else if entry.encrypted {
                                    row.text("是");
                                } else {
                                    row.text("否");
                                }
                            }
                        });
                    if let Some(end) = drag_end {
                        actions.push(Action::DragEnded(end));
                    }
                    let new_selected = selected
                        .and_then(|index| entries.get(index))
                        .map(|entry| entry.path.clone());
                    if response.changed() && new_selected != previous_selected {
                        match new_selected.clone() {
                            Some(path) => {
                                let is_file = entries
                                    .iter()
                                    .find(|entry| entry.path == path)
                                    .is_some_and(|entry| !entry.is_dir);
                                actions.push(Action::Select(Some(path.clone())));
                                if is_file {
                                    actions.push(Action::Preview(path));
                                } else {
                                    actions.push(Action::ClearPreview);
                                }
                            }
                            None => {
                                actions.push(Action::Select(None));
                                actions.push(Action::ClearPreview);
                            }
                        }
                    }
                    if let Some(index) = response.activated()
                        && let Some(entry) = entries.get(index)
                    {
                        if entry.is_dir {
                            actions.push(Action::List(entry.path.clone()));
                        } else {
                            actions.push(Action::Select(Some(entry.path.clone())));
                            actions.push(Action::Preview(entry.path.clone()));
                        }
                    }
                }

                // Extract row.
                let extract_running = self
                    .extract
                    .as_ref()
                    .is_some_and(|state| state.is_running());
                let has_file_selected = self.nav.selected_file().is_some();
                let has_files = self.nav.entries.iter().any(|entry| !entry.is_dir);
                ui.container(Style::row().w_fill().gap(8.0).items_center())
                    .children(|ui| {
                        let extract_selected = if has_file_selected {
                            ui.button("提取选中").primary()
                        } else {
                            ui.button("提取选中")
                        };
                        if extract_selected
                            .disabled(extract_running || !has_file_selected)
                            .clicked()
                        {
                            actions.push(Action::Extract { whole: false });
                        }
                        let extract_all = if has_file_selected {
                            ui.button("提取全部")
                        } else {
                            ui.button("提取全部").primary()
                        };
                        if extract_all
                            .disabled(extract_running || !has_files)
                            .clicked()
                        {
                            actions.push(Action::Extract { whole: true });
                        }
                        if ui
                            .button("取消提取")
                            .ghost()
                            .disabled(!extract_running)
                            .clicked()
                        {
                            actions.push(Action::CancelExtract);
                        }
                        if let Some(dest) = dest_text.as_deref() {
                            ui.text(format!("提取到：{dest}")).text_sm().muted();
                        }
                    });

                // Drag-out row (F-05 cache baseline): staged payload + cache usage.
                ui.container(Style::row().w_fill().gap(8.0).items_center())
                    .children(|ui| {
                        match &self.dragout {
                            DragoutStage::Idle => {
                                ui.text("拖出：选中条目后会自动准备拖出缓存，再把选中的行拖到资源管理器。")
                                    .text_sm()
                                    .muted();
                            }
                            DragoutStage::Staging {
                                target,
                                paths,
                                done,
                                ..
                            } => {
                                ui.spinner();
                                ui.text(format!(
                                    "正在准备拖出缓存：{}（{}/{} 项）…",
                                    entry_name(target),
                                    (*done).min(paths.len()),
                                    paths.len()
                                ))
                                .text_sm();
                                if ui.button("取消拖出").small().clicked() {
                                    actions.push(Action::CancelDragout);
                                }
                            }
                            DragoutStage::Ready {
                                target,
                                paths,
                                bytes,
                                ..
                            } => {
                                ui.badge("可拖出").success();
                                ui.text(format!(
                                    "{}：{} 项已缓存（{}），把选中的行拖到资源管理器即可复制。",
                                    entry_name(target),
                                    paths.len(),
                                    format_size(*bytes)
                                ))
                                .text_sm();
                                if ui.button("取消拖出").small().clicked() {
                                    actions.push(Action::CancelDragout);
                                }
                            }
                        }
                        ui.spacer();
                        ui.text(self.dragout_cache.usage_text()).text_sm().muted();
                        if ui.button("清理缓存").small().clicked() {
                            actions.push(Action::ClearDragoutCache);
                        }
                    });
                if let Some(message) = self.dragout_message.as_deref() {
                    ui.container(Style::row().w_fill().gap(6.0).items_center())
                        .children(|ui| {
                            ui.badge("拖出").danger();
                            ui.text(message).text_sm();
                        });
                }

                // Extraction progress / outcome.
                if let Some(state) = self.extract.as_ref() {
                    ui.container(Style::row().w_fill().gap(8.0).items_center())
                        .children(|ui| {
                            ui.progress(state.fraction()).w_fill();
                        });
                    let text = state.summary_text();
                    let tone = match &state.status {
                        ExtractStatus::Running => None,
                        ExtractStatus::Done(_) => Some("成功"),
                        ExtractStatus::Failed(_) => Some("失败"),
                        ExtractStatus::Cancelled => Some("已取消"),
                    };
                    ui.container(Style::row().w_fill().gap(6.0).items_center())
                        .children(|ui| {
                            match tone {
                                Some("成功") => {
                                    ui.badge("成功").success();
                                }
                                Some("失败") => {
                                    ui.badge("失败").danger();
                                }
                                Some(_) => {
                                    ui.badge("已取消");
                                }
                                None => {}
                            }
                            ui.text(text);
                        });
                    if let Some(progress_text) = progress_detail(state) {
                        ui.text(progress_text).text_sm().muted();
                    }
                }

                // Preview area.
                match &self.preview {
                    PreviewState::None => {}
                    PreviewState::Loading { path } => {
                        ui.container(Style::row().w_fill().gap(8.0).items_center())
                            .children(|ui| {
                                ui.spinner();
                                ui.text(format!("正在加载预览：{}…", entry_name(path)))
                                    .text_sm();
                            });
                    }
                    PreviewState::Text { path, preview } => {
                        ui.container(Style::row().w_fill().gap(6.0).items_center())
                            .children(|ui| {
                                ui.text(format!("预览：{}", entry_name(path)))
                                    .font_semibold();
                                if preview.truncated {
                                    ui.badge("已截断").warning();
                                }
                                ui.text(format!("显示 {} 字节", preview.shown_bytes))
                                    .text_sm()
                                    .muted();
                            });
                        if preview.truncated {
                            ui.text("文本超过 256 KB，仅显示前 256 KB；完整内容请提取后查看。")
                                .text_sm()
                                .muted();
                        }
                        let theme = ui.theme();
                        ui.scroll()
                            .w_fill()
                            .h(220.0)
                            .gap(2.0)
                            .padding(Edges::all(12.0))
                            .bg(theme.surface)
                            .border(1, theme.border)
                            .rounded(theme.radius)
                            .children(|ui| {
                                ui.text(&preview.text).mono().text_sm();
                            });
                    }
                    PreviewState::Image { path, bitmap } => {
                        let (bw, bh) = bitmap.size();
                        let (bw, bh) = (bw.max(1) as f32, bh.max(1) as f32);
                        let scale = (480.0 / bw).min(300.0 / bh).min(1.0);
                        let width = (bw * scale).max(1.0);
                        let height = (bh * scale).max(1.0);
                        ui.container(Style::row().w_fill().gap(6.0).items_center())
                            .children(|ui| {
                                ui.text(format!("预览：{}", entry_name(path)))
                                    .font_semibold();
                                ui.text(format!("{} × {} 像素", bw as u32, bh as u32))
                                    .text_sm()
                                    .muted();
                            });
                        ui.image(bitmap)
                            .alt(format!("图片预览：{}", entry_name(path)))
                            .size(width, height);
                    }
                    PreviewState::Other { path } => {
                        let name = entry_name(path).to_string();
                        let theme = ui.theme();
                        ui.container(
                            Style::column()
                                .w_fill()
                                .gap(6.0)
                                .px(12.0)
                                .py(10.0)
                                .bg(theme.surface)
                                .border(1, theme.border)
                                .rounded(theme.radius),
                        )
                            .children(|ui| {
                                ui.text(format!("预览：{name}")).font_semibold();
                                ui.text("该类型暂不支持内联预览，请先提取后查看。")
                                    .text_sm()
                                    .muted();
                                if ui.button("提取该文件").small().clicked() {
                                    actions.push(Action::Extract { whole: false });
                                }
                            });
                    }
                    PreviewState::Error { path, message } => {
                        ui.container(Style::row().w_fill().gap(6.0).items_center())
                            .children(|ui| {
                                ui.badge("错误").danger();
                                ui.text(format!("预览 {} 失败：{message}", entry_name(path)));
                            });
                    }
                }
            }

            // Last result text.
            if !self.last_result.is_empty() {
                let theme = ui.theme();
                ui.container(
                    Style::column()
                        .w_fill()
                        .gap(2.0)
                        .px(12.0)
                        .py(8.0)
                        .bg(theme.surface)
                        .border(1, theme.border)
                        .rounded(theme.radius),
                )
                .children(|ui| {
                    ui.text("最近结果").text_sm().muted();
                    ui.text(&self.last_result).text_sm();
                });
            }

            // Status line.
            ui.text(&self.status).text_sm().muted();
        });

        for action in actions {
            self.apply_action(action, base_dir);
        }
    }

    /// Render the password dialog; called at top level after the main column.
    pub fn dialogs(&mut self, ui: &mut Ui<'_>, base_dir: &Path) {
        self.waker = Some(ui.waker());
        self.drain();
        if !self.password.visible {
            return;
        }
        let mut actions: Vec<Action> = Vec::new();
        let _ = ui
            .dialog(DLG_BROWSE_PASSWORD)
            .title("输入密码")
            .children(|ui| {
                ui.text(format!(
                    "{} 已加密，请输入密码。",
                    self.password.archive_name
                ))
                .text_sm()
                .muted();
                if ui
                    .text_input(&mut self.password.input)
                    .password()
                    .revealable()
                    .w_fill()
                    .autofocus()
                    .placeholder("密码")
                    .submitted()
                {
                    actions.push(Action::SubmitPassword);
                }
                if let Some(error) = self.password.error.as_deref() {
                    ui.container(Style::row().w_fill().gap(6.0).items_center())
                        .children(|ui| {
                            ui.badge("错误").danger();
                            ui.text(error);
                        });
                }
                if self.password.attempts > 0 {
                    ui.text(format!(
                        "已提交 {} 次密码，可重试。",
                        self.password.attempts
                    ))
                    .text_sm()
                    .muted();
                }
                ui.container(Style::row().w_fill().gap(8.0).items_center().justify_end())
                    .children(|ui| {
                        if ui.button("取消").clicked() {
                            actions.push(Action::CancelPassword);
                        }
                        if ui.button("确定").primary().clicked() {
                            actions.push(Action::SubmitPassword);
                        }
                    });
            });
        for action in actions {
            self.apply_action(action, base_dir);
        }
    }
}

fn dir_label(dir: &str) -> String {
    if dir.is_empty() {
        "根目录".to_string()
    } else {
        format!("/{dir}")
    }
}

fn progress_detail(state: &ExtractState) -> Option<String> {
    if !state.is_running() {
        return None;
    }
    let text = crate::util::progress_text(&state.progress);
    if text.is_empty() { None } else { Some(text) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use tuckvyn_app::{ArchiveService, CreateRequest, Progress};
    use tuckvyn_core::ArchiveError;
    use tuckvyn_core::{CompressionLevel, FormatId, MethodChoice};

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tuckvyn-browse-page-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_zip(dir: &Path, name: &str) -> PathBuf {
        let src = dir.join("zip-src");
        std::fs::create_dir_all(src.join("docs")).unwrap();
        std::fs::write(
            src.join("docs").join("readme.txt"),
            b"hello from real archive\n",
        )
        .unwrap();
        std::fs::write(src.join("notes.txt"), b"notes\n").unwrap();
        let archive = dir.join(name);
        let service = ArchiveService::new();
        let token = CancelToken::new();
        let mut request = CreateRequest::new(
            vec![src.join("docs"), src.join("notes.txt")],
            &archive,
            FormatId::Zip,
        );
        request.method = MethodChoice::Auto;
        request.level = CompressionLevel::Fast;
        let mut progress = |_snapshot: &Progress| {};
        service
            .create_archive(&request, &token, &mut progress)
            .expect("create zip fixture");
        archive
    }

    fn wait_until(
        page: &mut BrowsePage,
        timeout: Duration,
        mut done: impl FnMut(&BrowsePage) -> bool,
    ) -> bool {
        let start = Instant::now();
        loop {
            page.drain();
            if done(page) {
                return true;
            }
            if start.elapsed() > timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn open_lists_previews_and_extracts_through_workers() {
        let dir = temp_dir("flow");
        let archive = make_zip(&dir, "sample.zip");
        let base = dir.join("out-base");
        let mut page = BrowsePage::new();
        page.open_internal(archive.clone());

        assert!(wait_until(&mut page, Duration::from_secs(5), |page| {
            page.session.is_some() && page.pending_list.is_none() && !page.nav.entries.is_empty()
        }));
        assert_eq!(page.archive_name, "sample.zip");
        assert_eq!(page.format_text, "ZIP");
        assert!(!page.opening);
        assert!(!page.password.visible);
        assert_eq!(page.nav.current_dir, "");
        assert_eq!(page.nav.entries.len(), 2);
        assert_eq!(page.nav.entries[0].path, "docs");
        assert!(page.nav.entries[0].is_dir);
        assert_eq!(page.nav.entries[1].path, "notes.txt");
        assert!(page.status.contains("2 项"));

        // Enter docs/ on the worker thread.
        page.request_list("docs");
        assert!(wait_until(&mut page, Duration::from_secs(5), |page| {
            page.pending_list.is_none()
                && page
                    .nav
                    .entries
                    .iter()
                    .any(|entry| entry.path == "docs/readme.txt")
        }));
        assert_eq!(page.nav.current_dir, "docs");

        // Preview the text entry.
        page.request_preview("docs/readme.txt");
        assert!(matches!(page.preview, PreviewState::Loading { .. }));
        assert!(wait_until(&mut page, Duration::from_secs(5), |page| {
            matches!(page.preview, PreviewState::Text { .. })
        }));
        if let PreviewState::Text { preview, .. } = &page.preview {
            assert_eq!(preview.text, "hello from real archive\n");
            assert!(!preview.truncated);
        }

        // Selecting a directory is not extractable; selecting the file is.
        page.nav.selected = Some("docs".to_string());
        assert!(page.nav.selected_file().is_none());
        page.nav.selected = Some("docs/readme.txt".to_string());
        assert!(page.nav.selected_file().is_some());

        // Extract all through the worker thread.
        page.start_extract(true, &base);
        assert!(
            page.extract
                .as_ref()
                .is_some_and(|state| state.is_running())
        );
        assert!(wait_until(&mut page, Duration::from_secs(5), |page| {
            page.extract
                .as_ref()
                .is_some_and(|state| !state.is_running())
        }));
        let state = page.extract.as_ref().unwrap();
        assert!(
            matches!(&state.status, ExtractStatus::Done(summary) if summary.entries_written == 3),
            "unexpected status: {:?}",
            state.status
        );
        let dest = default_extract_dest(&archive, &base);
        assert!(dest.join("docs").join("readme.txt").is_file());
        assert!(dest.join("notes.txt").is_file());
        assert!(page.last_result.contains("写入 3 个条目"));
        assert!(page.error.is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn large_text_preview_is_truncated_to_256kb() {
        let dir = temp_dir("large-text");
        let src = dir.join("zip-src");
        std::fs::create_dir_all(&src).unwrap();
        let big = src.join("big.txt");
        std::fs::write(&big, vec![b'a'; 300 * 1024]).unwrap();
        let archive = dir.join("big.zip");
        let service = ArchiveService::new();
        let token = CancelToken::new();
        let mut request = CreateRequest::new(vec![big], &archive, FormatId::Zip);
        request.method = MethodChoice::Auto;
        request.level = CompressionLevel::Fast;
        let mut progress = |_snapshot: &Progress| {};
        service
            .create_archive(&request, &token, &mut progress)
            .expect("create zip fixture");

        let mut page = BrowsePage::new();
        page.open_internal(archive);
        assert!(wait_until(&mut page, Duration::from_secs(5), |page| {
            page.session.is_some() && page.pending_list.is_none() && !page.nav.entries.is_empty()
        }));
        let entry = page
            .nav
            .entries
            .iter()
            .find(|entry| entry.path == "big.txt")
            .expect("big.txt is listed");
        assert_eq!(entry.size, Some(300 * 1024));

        // The real backend rejects a read budget smaller than the entry, so
        // the worker must request the whole entry and truncate afterwards.
        page.request_preview("big.txt");
        assert!(wait_until(&mut page, Duration::from_secs(5), |page| {
            matches!(
                page.preview,
                PreviewState::Text { .. } | PreviewState::Error { .. }
            )
        }));
        match &page.preview {
            PreviewState::Text { preview, .. } => {
                assert!(preview.truncated);
                assert_eq!(preview.shown_bytes, crate::browse::TEXT_PREVIEW_LIMIT);
                assert_eq!(preview.text.len(), crate::browse::TEXT_PREVIEW_LIMIT);
                assert!(preview.text.bytes().all(|byte| byte == b'a'));
            }
            PreviewState::Error { message, .. } => panic!("preview failed: {message}"),
            _ => unreachable!(),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn opening_a_missing_archive_sets_the_error_bar() {
        let dir = temp_dir("missing");
        let missing = dir.join("nope.zip");
        let mut page = BrowsePage::new();
        page.open_internal(missing);
        assert!(wait_until(&mut page, Duration::from_secs(5), |page| {
            !page.opening && page.error.is_some()
        }));
        assert!(page.error.as_deref().unwrap().contains("打开归档失败"));
        assert!(page.session.is_none());
        assert!(!page.password.visible);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn password_prompt_state_retries_and_cancel_invalidates() {
        let mut page = BrowsePage::new();
        page.archive_name = "secret.zip".to_string();
        page.pending_open_path = Some(PathBuf::from("secret.zip"));
        page.password.open("secret.zip");
        page.password.visible = true;
        page.password.input = "wrong".to_string();
        page.apply_action(Action::SubmitPassword, Path::new(""));
        // The submit clears the field and bumps the attempt count.
        assert_eq!(page.password.attempts, 1);
        assert!(page.password.input.is_empty());
        // Simulate the worker reporting a wrong password.
        page.opening = false;
        page.apply_open(OpenResult {
            session_id: page.session_id,
            path: PathBuf::from("secret.zip"),
            result: Err(ArchiveError::WrongPassword),
        });
        assert!(page.password.visible);
        assert!(page.password.error.is_some());
        assert!(!page.opening);
        assert_eq!(page.password.attempts, 1);

        // Retry with an empty input: stays open with a hint, no new attempt.
        page.apply_action(Action::SubmitPassword, Path::new(""));
        assert_eq!(page.password.attempts, 1);
        assert!(
            page.password
                .error
                .as_deref()
                .unwrap()
                .contains("请输入密码")
        );

        // Cancel clears the prompt and invalidates in-flight opens.
        let session_before = page.session_id;
        page.apply_action(Action::CancelPassword, Path::new(""));
        assert!(!page.password.visible);
        assert!(page.pending_open_path.is_none());
        assert_ne!(page.session_id, session_before);
    }

    #[test]
    fn stale_open_results_are_ignored() {
        let dir = temp_dir("stale");
        let archive = make_zip(&dir, "stale.zip");
        let mut page = BrowsePage::new();
        page.session_id = 7;
        page.apply_open(OpenResult {
            session_id: 6,
            path: archive.clone(),
            result: api::browse_open_with_encoding(&archive, None, None),
        });
        assert!(page.session.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn encoding_fixture(relative: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/encoding")
            .join(relative)
    }

    fn wait_listed(page: &mut BrowsePage, expected: &str) -> bool {
        wait_until(page, Duration::from_secs(10), |page| {
            page.session.is_some()
                && !page.opening
                && page.pending_list.is_none()
                && page
                    .listed_entries()
                    .iter()
                    .any(|entry| entry.path == expected)
        })
    }

    #[test]
    fn encoding_text_names_the_encoding_and_its_source() {
        use tuckvyn_core::NameEncodingSource;

        assert_eq!(encoding_text(None), "编码: 未知");
        assert_eq!(
            encoding_text(Some(EncodingSummary::new(
                NameEncoding::Utf8,
                NameEncodingSource::FlagUtf8
            ))),
            "编码: UTF-8（标志）"
        );
        assert_eq!(
            encoding_text(Some(EncodingSummary::new(
                NameEncoding::Utf8,
                NameEncodingSource::ValidUtf8
            ))),
            "编码: UTF-8（UTF-8）"
        );
        assert_eq!(
            encoding_text(Some(EncodingSummary::new(
                NameEncoding::Gbk,
                NameEncodingSource::Auto { confidence: 95 }
            ))),
            "编码: GBK（自动 95%）"
        );
        assert_eq!(
            encoding_text(Some(EncodingSummary::new(
                NameEncoding::Gbk,
                NameEncodingSource::Manual
            ))),
            "编码: GBK（手动）"
        );
        assert_eq!(
            encoding_text(Some(EncodingSummary::new(
                NameEncoding::Cp437,
                NameEncodingSource::FallbackCp437
            ))),
            "编码: CP437（默认）"
        );

        assert_eq!(encoding_choice_label("auto"), "自动检测");
        assert_eq!(encoding_choice_label("gbk"), "GBK");
        assert_eq!(encoding_choice_label("gb18030"), "GB18030");
        assert_eq!(encoding_choice_label("shift_jis"), "Shift_JIS");
        assert_eq!(encoding_choice_label("missing"), "自动检测");
        for (value, label) in ENCODING_OPTIONS {
            if value == "auto" {
                continue;
            }
            let parsed = NameEncoding::from_label(value)
                .unwrap_or_else(|| panic!("encoding option {value} must parse ({label})"));
            assert_eq!(parsed.name(), label);
        }
    }

    #[test]
    fn automatic_detection_is_shown_and_can_be_overridden_in_the_browse_page() {
        let archive = encoding_fixture("zip/gbk_hard.zip");
        let original_bytes = std::fs::read(&archive).expect("read fixture bytes");
        let mut page = BrowsePage::new();
        page.open_internal(archive.clone());

        // A short legacy name cannot be detected with confidence; the
        // CP437 fallback is shown and its mis-decoded name is visible.
        assert!(wait_listed(&mut page, "╓╨.txt"));
        assert_eq!(page.encoding_choice, "auto");
        assert_eq!(page.encoding_text, "编码: CP437（默认）");
        assert!(page.error.is_none());
        assert_eq!(page.archive_name, "gbk_hard.zip");

        // Manual override: only the display name changes.
        page.apply_action(Action::Encoding("gbk"), Path::new(""));
        assert_eq!(page.encoding_choice, "gbk");
        assert!(page.opening);
        assert!(page.status.contains("GBK"));
        assert!(wait_listed(&mut page, "中.txt"));
        assert_eq!(page.encoding_text, "编码: GBK（手动）");

        // Switching back to automatic restores the detected fallback.
        page.apply_action(Action::Encoding("auto"), Path::new(""));
        assert_eq!(page.encoding_choice, "auto");
        assert!(wait_listed(&mut page, "╓╨.txt"));
        assert_eq!(page.encoding_text, "编码: CP437（默认）");

        // Choosing the already active encoding does not reopen the archive.
        let session_before = page.session_id;
        page.apply_action(Action::Encoding("auto"), Path::new(""));
        assert_eq!(page.session_id, session_before);

        assert_eq!(
            std::fs::read(&archive).expect("read fixture bytes again"),
            original_bytes,
            "encoding switches must never modify the archive"
        );
    }

    #[test]
    fn automatic_detection_reports_confidence_for_mixed_archives() {
        let archive = encoding_fixture("zip/gbk_mixed.zip");
        let mut page = BrowsePage::new();
        page.open_internal(archive);
        assert!(wait_listed(&mut page, "项目报告-2026年第一季度.docx"));
        assert_eq!(page.encoding_text, "编码: GBK（自动 95%）");
        assert_eq!(page.encoding_choice, "auto");
    }

    /// A page whose drag-out cache lives under `dir/cache`, so drag-out tests
    /// never touch the shared default cache root.
    fn page_with_cache(dir: &Path) -> BrowsePage {
        let mut page = BrowsePage::new();
        page.dragout_cache = DragoutCache::new(dir.join("cache"), dragout::DEFAULT_QUOTA_MB);
        page
    }

    fn make_encrypted_zip(dir: &Path, name: &str, password: &str) -> PathBuf {
        let src = dir.join("enc-src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("secret.txt"), b"top secret payload").unwrap();
        let archive = dir.join(name);
        let service = ArchiveService::new();
        let token = CancelToken::new();
        let mut request = CreateRequest::new(vec![src.join("secret.txt")], &archive, FormatId::Zip);
        request.method = MethodChoice::Auto;
        request.level = CompressionLevel::Fast;
        request.password = crate::util::secret_from_input(password);
        let mut progress = |_snapshot: &Progress| {};
        service
            .create_archive(&request, &token, &mut progress)
            .expect("create encrypted zip fixture");
        archive
    }

    #[test]
    fn selecting_an_entry_stages_a_real_path_in_the_bounded_cache() {
        let dir = temp_dir("dragout");
        let archive = make_zip(&dir, "sample.zip");
        let mut page = page_with_cache(&dir);
        page.open_internal(archive.clone());
        assert!(wait_until(&mut page, Duration::from_secs(5), |page| {
            page.session.is_some() && page.pending_list.is_none() && !page.nav.entries.is_empty()
        }));

        // Selecting a directory stages the directory and its whole tree in the
        // cache; the row becomes draggable only once staging is Ready.
        assert!(page.drag_payload_for("docs").is_none());
        page.apply_action(Action::Select(Some("docs".to_string())), &dir);
        assert!(matches!(page.dragout, DragoutStage::Staging { .. }));
        assert!(
            !page.password.visible,
            "an unlocked archive never prompts mid-staging"
        );
        assert!(
            wait_until(&mut page, Duration::from_secs(5), |page| {
                matches!(page.dragout, DragoutStage::Ready { .. })
            }),
            "drag-out staging did not finish: {}",
            page.status
        );
        let payload = page
            .drag_payload_for("docs")
            .expect("docs row is draggable");
        assert_eq!(payload.len(), 1);
        let cached_dir = &payload[0];
        assert!(
            cached_dir.is_dir(),
            "a dragged directory is a real directory"
        );
        assert_eq!(
            std::fs::read(cached_dir.join("readme.txt")).unwrap(),
            b"hello from real archive\n"
        );
        assert!(cached_dir.starts_with(dir.join("cache")));
        // The cache never writes next to the archive or into the extraction dir.
        assert!(!dir.join("docs").exists());
        assert!(page.drag_payload_for("notes.txt").is_none());
        assert_eq!(page.dragout_cache().task_count(), 1);
        assert!(page.dragout_cache().used_bytes() > 0);
        assert!(
            page.status.contains("已准备好拖出 docs"),
            "status: {}",
            page.status
        );
        // docs/ stages the directory itself plus its readme.txt.
        assert!(page.status.contains("2 项"), "status: {}", page.status);

        // Dropped on Explorer: report the cache path and keep the payload.
        page.apply_action(Action::DragEnded(DragEnd::Dropped), &dir);
        assert!(
            page.status.contains("已拖出 docs"),
            "status: {}",
            page.status
        );
        assert!(page.last_result.contains("已拖出 docs"));
        assert!(matches!(page.dragout, DragoutStage::Ready { .. }));

        // Drag cancelled: the cache stays for another attempt.
        page.apply_action(Action::DragEnded(DragEnd::Cancelled), &dir);
        assert!(
            page.status.contains("已取消拖出"),
            "status: {}",
            page.status
        );
        assert!(matches!(page.dragout, DragoutStage::Ready { .. }));

        // Selecting a file replaces the staged task and removes the old one.
        page.apply_action(Action::Select(Some("notes.txt".to_string())), &dir);
        assert!(wait_until(&mut page, Duration::from_secs(5), |page| {
            matches!(&page.dragout, DragoutStage::Ready { target, .. } if target == "notes.txt")
        }));
        assert_eq!(page.dragout_cache().task_count(), 1);
        assert!(
            !cached_dir.exists(),
            "the previous task directory is removed"
        );
        let payload = page
            .drag_payload_for("notes.txt")
            .expect("notes row is draggable");
        assert_eq!(std::fs::read(&payload[0]).unwrap(), b"notes\n");
        assert!(page.drag_payload_for("docs").is_none());

        // "清理缓存" removes the payload and returns to Idle.
        page.apply_action(Action::ClearDragoutCache, &dir);
        assert!(matches!(page.dragout, DragoutStage::Idle));
        assert_eq!(page.dragout_cache().task_count(), 0);
        assert!(!payload[0].exists());
        assert!(
            page.status.contains("已清理拖出缓存"),
            "status: {}",
            page.status
        );
        assert!(page.drag_payload_for("notes.txt").is_none());

        // "取消拖出" also cancels a staging attempt and cleans up.
        page.apply_action(Action::Select(Some("notes.txt".to_string())), &dir);
        page.apply_action(Action::CancelDragout, &dir);
        assert!(matches!(page.dragout, DragoutStage::Idle));
        assert_eq!(page.dragout_cache().task_count(), 0);
        assert!(
            page.status.contains("已取消拖出"),
            "status: {}",
            page.status
        );
        // The worker may still deliver a late result: it must be ignored.
        std::thread::sleep(Duration::from_millis(60));
        page.drain();
        assert!(matches!(page.dragout, DragoutStage::Idle));
        assert_eq!(page.dragout_cache().task_count(), 0);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn encrypted_archive_must_be_unlocked_before_a_drag_out() {
        let dir = temp_dir("dragout-enc");
        let password = "pw-dragout-123";
        let archive = make_encrypted_zip(&dir, "locked.zip", password);
        let mut page = page_with_cache(&dir);
        page.open_internal(archive.clone());
        assert!(wait_until(&mut page, Duration::from_secs(5), |page| {
            page.session.is_some() && page.pending_list.is_none() && !page.nav.entries.is_empty()
        }));
        // ZIP metadata is readable without a password, so listing worked...
        assert!(!page.password.visible);

        // ...but selecting the encrypted entry for drag-out asks for the
        // password first and stages nothing.
        page.apply_action(Action::Select(Some("secret.txt".to_string())), &dir);
        assert!(
            page.password.visible,
            "drag-out must prompt for the password"
        );
        assert_eq!(page.resume_dragout_path.as_deref(), Some("secret.txt"));
        assert!(matches!(page.dragout, DragoutStage::Idle));
        assert_eq!(page.dragout_cache().task_count(), 0);
        assert!(page.drag_payload_for("secret.txt").is_none());
        assert!(page.status.contains("已加密"), "status: {}", page.status);

        // Cancelling the prompt leaves nothing staged and forgets the request.
        page.apply_action(Action::CancelPassword, &dir);
        assert!(!page.password.visible);
        assert_eq!(page.resume_dragout_path, None);
        assert_eq!(page.dragout_cache().task_count(), 0);

        // Unlock with the right password: the pending drag-out is staged
        // automatically once the unlocked session is listed, without a second
        // prompt in the middle of the drag.
        page.apply_action(Action::Select(Some("secret.txt".to_string())), &dir);
        assert!(page.password.visible);
        page.password.input = password.to_string();
        page.apply_action(Action::SubmitPassword, &dir);
        assert!(
            wait_until(&mut page, Duration::from_secs(5), |page| {
                matches!(&page.dragout, DragoutStage::Ready { target, .. } if target == "secret.txt")
            }),
            "unlock + staging did not finish: {}",
            page.status
        );
        assert!(
            !page.password.visible,
            "no password prompt during the drag itself"
        );
        let payload = page
            .drag_payload_for("secret.txt")
            .expect("unlocked entry is draggable");
        assert_eq!(std::fs::read(&payload[0]).unwrap(), b"top secret payload");
        assert!(payload[0].starts_with(dir.join("cache")));
        assert!(
            !dir.join("secret.txt").exists(),
            "plaintext stays in the cache only"
        );
        assert_eq!(page.dragout_cache().task_count(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
