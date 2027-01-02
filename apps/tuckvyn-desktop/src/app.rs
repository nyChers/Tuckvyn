//! Main window of the Tuckvyn desktop shell: toolbar, archive table, progress,
//! result line, and the extract / create / test / about / password dialogs.
//!
//! Threading model: archive work runs on a worker thread (see `worker.rs`).
//! The worker reports through an `mpsc` channel and wakes the UI through the
//! cpui [`Waker`]. `update()` drains the channel into plain state and queues
//! UI requests (toasts, dialog opens); `ui()` renders that state and applies
//! the queued requests. The UI thread never blocks on archive work.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use cpui::{
    Align, App, AppControl, Bitmap, Edges, FileDialog, FileDialogOutcome, IconName, Style,
    TableColumn, Ui, Waker, Window,
};
use tuckvyn_app::{
    ArchiveService, CancelToken, ConflictPolicy, CreateRequest, ExtractEntries, ExtractRequest,
    Progress, codec_caps, codec_mode,
};
use tuckvyn_core::{
    ArchiveError, CompressionLevel, FormatCapabilities, FormatId, Method, MethodChoice,
};

use crate::browse_page::BrowsePage;
use crate::plugins_page::PluginsPage;
use crate::prefs::{Prefs, ThemeMode};
use crate::util::{
    ArchiveView, LEVEL_OPTIONS, OPEN_ARCHIVE_EXTENSIONS, codec_mode_label, create_result_text,
    default_extract_dest, describe_error, display_path, error_hint, extract_result_text,
    file_name_of, flag_label, format_label, is_password_error, looks_like_archive,
    progress_fraction, progress_text, save_filter_extensions, secret_from_input,
    suggested_file_name, test_result_text,
};
use crate::worker::{JobEvent, JobKind, JobOutcome, Notify, spawn_job};

/// Dialog keys (hashed by cpui to address the dialog state).
const DLG_ABOUT: &str = "tuckvyn.about";
const DLG_PASSWORD: &str = "tuckvyn.password";
const DLG_EXTRACT: &str = "tuckvyn.extract";
const DLG_CREATE: &str = "tuckvyn.create";
const DLG_TEST: &str = "tuckvyn.test";

/// File-dialog keys.
const FD_OPEN: &str = "tuckvyn.fd.open";
const FD_EXTRACT_DIR: &str = "tuckvyn.fd.extract_dir";
const FD_CREATE_FILES: &str = "tuckvyn.fd.create_files";
const FD_CREATE_FOLDER: &str = "tuckvyn.fd.create_folder";
const FD_CREATE_DEST: &str = "tuckvyn.fd.create_dest";

const PRODUCT_NAME: &str = "Tuckvyn 压缩管理器";

/// The job currently shown in the progress row.
struct RunningJob {
    id: u64,
    title: &'static str,
    tag: JobTag,
    can_cancel: bool,
    cancelling: bool,
    token: CancelToken,
}

/// Context remembered for a running job so its outcome can be reported in a
/// user-meaningful way.
#[derive(Clone)]
enum JobTag {
    List { archive: PathBuf },
    Extract { archive: PathBuf },
    Create { destination: PathBuf },
    Test { archive: PathBuf },
}

impl JobTag {
    fn title(&self) -> &'static str {
        match self {
            Self::List { .. } => "打开",
            Self::Extract { .. } => "解压",
            Self::Create { .. } => "新建压缩包",
            Self::Test { .. } => "测试",
        }
    }
}

/// A pending password prompt for an encrypted archive that failed to list.
/// Deliberately not `Debug`: the typed password must not end up in logs.
struct PendingPassword {
    archive: PathBuf,
    input: String,
    error: Option<String>,
}

enum ToastTone {
    Info,
    Success,
    Warning,
    Danger,
}

/// A UI action requested from state code (where no `Ui` is available).
enum UiRequest {
    OpenDialog(&'static str),
    Toast { title: String, tone: ToastTone },
}

/// User actions collected while rendering and applied after the frame.
enum Effect {
    OpenArchiveDialog,
    OpenExtractDialog,
    OpenCreateDialog,
    OpenTestDialog,
    OpenAboutDialog,
    ChooseExtractDir,
    AddCreateFiles,
    AddCreateFolder,
    ClearCreateSources,
    RemoveCreateSource(usize),
    ChooseCreateDest,
    FormatChanged,
    StartExtract,
    StartCreate,
    StartTest,
    CancelJob,
    SubmitPendingPassword,
    CancelPendingPassword,
    CloseDialog(&'static str),
    PrefsChanged,
}

/// A file-dialog result read once, when the dialog closes.
enum Picked {
    Chosen(Vec<PathBuf>),
    Cancelled,
    Unavailable,
}

struct AboutInfo {
    version: &'static str,
    codec_mode: String,
    codec_mode_hint: &'static str,
    supported: String,
    missing: String,
    backends: String,
    formats: Vec<String>,
}

/// Top-level page shown in the main window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Manager,
    Browse,
    Plugins,
}

impl Page {
    const ALL: [Page; 3] = [Page::Manager, Page::Browse, Page::Plugins];

    fn label(self) -> &'static str {
        match self {
            Page::Manager => "压缩管理",
            Page::Browse => "归档浏览",
            Page::Plugins => "插件",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Page::Manager => "打开、解压、新建和测试压缩包",
            Page::Browse => "像文件夹一样浏览归档内容，支持预览与提取",
            Page::Plugins => "查看内置与外部插件的状态与能力",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Page::Manager => IconName::Archive,
            Page::Browse => IconName::FolderOpen,
            Page::Plugins => IconName::Plug,
        }
    }
}

/// Application state of the single main window.
pub struct DesktopApp {
    prefs: Prefs,
    brand_icon: Bitmap,
    tx: Sender<JobEvent>,
    rx: Receiver<JobEvent>,
    formats: Vec<(FormatId, FormatCapabilities)>,
    about: AboutInfo,
    page: Page,
    browse_page: BrowsePage,
    plugins_page: PluginsPage,

    // Runtime state
    archive: Option<ArchiveView>,
    selected: Option<usize>,
    job: Option<RunningJob>,
    progress: Option<Progress>,
    progress_text: String,
    status: String,
    last_result: String,
    pending_ui: Vec<UiRequest>,
    pending_password: Option<PendingPassword>,
    next_job_id: u64,

    // Extract dialog fields
    extract_dest: String,
    extract_pass: String,
    extract_only_selected: bool,
    extract_conflict: ConflictPolicy,

    // Create dialog fields
    create_sources: Vec<PathBuf>,
    create_destination: String,
    create_format: FormatId,
    create_level: CompressionLevel,
    create_pass: String,
    create_overwrite: bool,

    // Test dialog fields
    test_pass: String,

    dialog_error: Option<String>,
}

impl DesktopApp {
    pub fn new() -> Self {
        let prefs = Prefs::load();
        let (tx, rx) = mpsc::channel();
        let service = ArchiveService::new();
        let formats = formats_or_fallback(&service);
        // Create offers only formats this build can write. When none can be
        // written the dialog falls back to ZIP so it stays usable and the
        // service can report the real error instead of the UI guessing.
        let writable: Vec<FormatId> = formats
            .iter()
            .filter(|(_, caps)| caps.can_write)
            .map(|(format, _)| *format)
            .collect();
        let create_format = writable.first().copied().unwrap_or(FormatId::Zip);
        let about = build_about(&formats);
        // F-05: the drag-out cache quota follows the persisted preference
        // (clamped to 256 MiB – 8 GiB by the cache itself).
        let mut browse_page = BrowsePage::new();
        browse_page.set_drag_quota_mb(prefs.drag_cache_quota_mb);

        Self {
            prefs,
            brand_icon: crate::brand_bitmap(),
            tx,
            rx,
            formats,
            about,
            page: Page::Manager,
            browse_page,
            plugins_page: PluginsPage::new(),
            archive: None,
            selected: None,
            job: None,
            progress: None,
            progress_text: String::new(),
            status: "就绪。点击“打开…”选择压缩包，或把压缩包拖入窗口。".to_string(),
            last_result: String::new(),
            pending_ui: Vec::new(),
            pending_password: None,
            next_job_id: 1,
            extract_dest: String::new(),
            extract_pass: String::new(),
            extract_only_selected: false,
            extract_conflict: ConflictPolicy::Fail,
            create_sources: Vec::new(),
            create_destination: String::new(),
            create_format,
            create_level: CompressionLevel::Normal,
            create_pass: String::new(),
            create_overwrite: false,
            test_pass: String::new(),
            dialog_error: None,
        }
    }

    fn busy(&self) -> bool {
        self.job.is_some()
    }

    fn busy_toast(&mut self) {
        self.toast("已有任务正在进行，请等待完成或先取消。", ToastTone::Warning);
    }

    fn toast(&mut self, title: impl Into<String>, tone: ToastTone) {
        self.pending_ui.push(UiRequest::Toast {
            title: title.into(),
            tone,
        });
    }

    fn persist_prefs(&mut self) {
        // Preferences are best-effort; a read-only profile must not break the
        // window or interrupt the current operation.
        let _ = self.prefs.save();
    }

    /// Drain all worker messages that arrived since the last call.
    fn drain_events(&mut self) {
        let mut events = Vec::new();
        while let Ok(event) = self.rx.try_recv() {
            events.push(event);
        }
        for event in events {
            self.apply_event(event);
        }
    }

    fn apply_event(&mut self, event: JobEvent) {
        match event {
            JobEvent::Progress { id, progress } => {
                if self.job.as_ref().map(|job| job.id) == Some(id) {
                    self.progress_text = progress_text(&progress);
                    self.progress = Some(progress);
                }
            }
            JobEvent::Finished { id, outcome } => {
                if self.job.as_ref().map(|job| job.id) != Some(id) {
                    // Stale result from a job the UI no longer tracks.
                    return;
                }
                let Some(job) = self.job.take() else {
                    return;
                };
                self.progress = None;
                self.progress_text.clear();
                self.apply_outcome(job.tag, outcome);
            }
        }
    }

    fn apply_outcome(&mut self, tag: JobTag, outcome: JobOutcome) {
        match outcome {
            JobOutcome::Listed { archive, entries } => {
                self.prefs.last_open_dir = archive.parent().map(|p| p.to_path_buf());
                self.persist_prefs();
                let file_name = file_name_of(&archive);
                let view = ArchiveView::from_entries(archive.clone(), &entries);
                let summary = view.summary();
                self.selected = None;
                self.archive = Some(view);
                self.status = format!("已打开 {file_name}：{summary}");
                self.toast(
                    format!("已打开 {file_name}（{} 个条目）", entries.len()),
                    ToastTone::Success,
                );
            }
            JobOutcome::Extracted {
                destination,
                outcome,
                elapsed_ms,
                ..
            } => {
                self.last_result = extract_result_text(&outcome, &destination, elapsed_ms);
                let clean = outcome.warnings.is_empty()
                    && outcome.entries_failed == 0
                    && outcome.entries_skipped == 0;
                let title = format!(
                    "解压完成：写入 {} 个条目到 {}",
                    outcome.entries_written,
                    file_name_of(&destination)
                );
                self.status = title.clone();
                self.toast(
                    title,
                    if clean {
                        ToastTone::Success
                    } else {
                        ToastTone::Warning
                    },
                );
            }
            JobOutcome::Created {
                destination,
                summary,
                elapsed_ms,
            } => {
                self.last_result = create_result_text(&summary, &destination, elapsed_ms);
                let title = format!("已新建压缩包：{}", file_name_of(&destination));
                self.status = title.clone();
                self.toast(
                    title,
                    if summary.warnings.is_empty() {
                        ToastTone::Success
                    } else {
                        ToastTone::Warning
                    },
                );
            }
            JobOutcome::Tested {
                archive,
                report,
                elapsed_ms,
            } => {
                self.last_result = test_result_text(&report, elapsed_ms);
                // Verifying an encrypted entry with a wrong password is
                // reported by the engine per entry (TestReport::ok == false
                // with an E_WRONG_PASSWORD / E_PASSWORD_REQUIRED failure),
                // not as an Err. Re-open the password form with a clear note
                // so the user can retry without reading the technical report.
                if !report.ok
                    && report.failures.iter().any(|failure| {
                        failure.code == "E_WRONG_PASSWORD" || failure.code == "E_PASSWORD_REQUIRED"
                    })
                {
                    let hint = if report
                        .failures
                        .iter()
                        .any(|failure| failure.code == "E_WRONG_PASSWORD")
                    {
                        "密码不正确，请重新输入。"
                    } else {
                        "该压缩包已加密，需要输入密码。"
                    };
                    self.status = format!("操作失败：{hint}");
                    self.dialog_error = Some(format!(
                        "{hint}（测试报告共 {} 项失败，详情见下方结果区）",
                        report.failures.len()
                    ));
                    self.pending_ui.push(UiRequest::OpenDialog(DLG_TEST));
                    self.toast("测试失败：密码不正确".to_string(), ToastTone::Danger);
                    return;
                }
                let (title, tone) = if report.ok {
                    (
                        format!("测试通过：{} 个条目校验无误", report.entries_tested),
                        ToastTone::Success,
                    )
                } else {
                    (
                        format!("测试失败：{} 项失败", report.failures.len()),
                        ToastTone::Danger,
                    )
                };
                self.status = format!("{}：{title}", file_name_of(&archive));
                self.toast(title, tone);
            }
            JobOutcome::Failed {
                error,
                cancelled,
                elapsed_ms,
            } => {
                if cancelled {
                    self.last_result = format!(
                        "{} 已取消（耗时 {}）。",
                        tag.title(),
                        crate::util::format_elapsed(elapsed_ms)
                    );
                    self.status = "操作已取消。".to_string();
                    self.toast("操作已取消。", ToastTone::Info);
                } else {
                    self.apply_error(tag, error, elapsed_ms);
                }
            }
        }
    }

    fn apply_error(&mut self, tag: JobTag, error: ArchiveError, elapsed_ms: u64) {
        if matches!(error, ArchiveError::Cancelled) {
            self.last_result = format!(
                "{} 已取消（耗时 {}）。",
                tag.title(),
                crate::util::format_elapsed(elapsed_ms)
            );
            self.status = "操作已取消。".to_string();
            self.toast("操作已取消。", ToastTone::Info);
            return;
        }
        match tag {
            JobTag::List { archive } => {
                if is_password_error(&error) {
                    let message = match error {
                        ArchiveError::WrongPassword => "密码不正确，请重新输入。".to_string(),
                        _ => "该压缩包已加密，需要输入密码。".to_string(),
                    };
                    self.status = format!("{} 需要密码。", file_name_of(&archive));
                    self.last_result =
                        format!("打开 {} 需要密码：{message}", file_name_of(&archive));
                    self.pending_password = Some(PendingPassword {
                        archive,
                        input: String::new(),
                        error: Some(message),
                    });
                    self.pending_ui.push(UiRequest::OpenDialog(DLG_PASSWORD));
                } else {
                    let text = describe_error(&error);
                    self.status = format!("打开失败：{}", error_hint(&error));
                    self.last_result = format!("打开 {} 失败：{text}", file_name_of(&archive));
                    self.toast("打开压缩包失败", ToastTone::Danger);
                }
            }
            JobTag::Extract { archive, .. } => {
                self.fail_form(DLG_EXTRACT, &archive, &error);
            }
            JobTag::Create { destination } => {
                let text = describe_error(&error);
                self.last_result = format!("新建 {} 失败：{text}", file_name_of(&destination));
                self.status = format!("新建失败：{}", error_hint(&error));
                self.dialog_error = Some(text);
                self.pending_ui.push(UiRequest::OpenDialog(DLG_CREATE));
                self.toast("新建压缩包失败", ToastTone::Danger);
            }
            JobTag::Test { archive } => {
                self.fail_form(DLG_TEST, &archive, &error);
            }
        }
    }

    fn fail_form(&mut self, dialog: &'static str, archive: &Path, error: &ArchiveError) {
        let text = describe_error(error);
        self.last_result = format!("{} 失败：{text}", file_name_of(archive));
        self.status = format!("操作失败：{}", error_hint(error));
        self.dialog_error = Some(text);
        self.pending_ui.push(UiRequest::OpenDialog(dialog));
        self.toast("操作失败，请查看错误详情。", ToastTone::Danger);
    }

    /// Start listing `archive`. `password_input` is the raw text from a
    /// password field (empty means "no password") and is converted into a
    /// zeroizing [`SecretBytes`] immediately.
    fn start_list(&mut self, waker: &Waker, archive: PathBuf, password_input: Option<String>) {
        let password = password_input.as_deref().and_then(secret_from_input);
        if !archive.is_file() {
            let message = format!(
                "无法打开 {}：文件不存在或不是普通文件。",
                display_path(&archive)
            );
            self.status = message.clone();
            self.last_result = message.clone();
            self.toast(message, ToastTone::Warning);
            return;
        }
        let kind = JobKind::List {
            archive: archive.clone(),
            password,
        };
        self.start_job(
            waker,
            kind,
            JobTag::List {
                archive: archive.clone(),
            },
        );
    }

    fn start_job(&mut self, waker: &Waker, kind: JobKind, tag: JobTag) {
        if self.busy() {
            self.busy_toast();
            return;
        }
        let title = kind.title();
        let can_cancel = kind.can_cancel();
        let id = self.next_job_id;
        self.next_job_id = self.next_job_id.wrapping_add(1).max(1);
        let token = CancelToken::new();
        let worker_token = token.clone();
        let wake = waker.clone();
        let notify: Notify = std::sync::Arc::new(move || wake.wake());
        let tx = self.tx.clone();
        spawn_job(id, kind, worker_token, tx, notify);

        self.progress = None;
        self.progress_text = format!("正在{title}…");
        self.status = format!("正在{title}…");
        self.job = Some(RunningJob {
            id,
            title,
            tag,
            can_cancel,
            cancelling: false,
            token,
        });
    }

    fn handle_filedialogs(&mut self, ui: &Ui<'_>, waker: &Waker) {
        if let Some(pick) = take_pick(ui, FD_OPEN) {
            match pick {
                Picked::Chosen(paths) => {
                    if let Some(path) = paths.into_iter().next() {
                        if self.busy() {
                            self.busy_toast();
                        } else {
                            self.start_list(waker, path, None);
                        }
                    }
                }
                Picked::Cancelled => {}
                Picked::Unavailable => {
                    self.toast("当前系统无法显示文件选择对话框。", ToastTone::Warning)
                }
            }
        }
        if let Some(pick) = take_pick(ui, FD_EXTRACT_DIR) {
            match pick {
                Picked::Chosen(paths) => {
                    if let Some(dir) = paths.into_iter().next() {
                        self.extract_dest = display_path(&dir);
                    }
                }
                Picked::Cancelled => {}
                Picked::Unavailable => {
                    self.toast("当前系统无法显示文件夹选择对话框。", ToastTone::Warning)
                }
            }
        }
        if let Some(pick) = take_pick(ui, FD_CREATE_FILES) {
            match pick {
                Picked::Chosen(paths) => {
                    let mut added = 0usize;
                    for path in paths {
                        if path.is_file() && !self.create_sources.contains(&path) {
                            self.create_sources.push(path);
                            added += 1;
                        }
                    }
                    if added > 0 {
                        self.toast(format!("已添加 {added} 个文件"), ToastTone::Success);
                    }
                }
                Picked::Cancelled => {}
                Picked::Unavailable => {
                    self.toast("当前系统无法显示文件选择对话框。", ToastTone::Warning)
                }
            }
        }
        if let Some(pick) = take_pick(ui, FD_CREATE_FOLDER) {
            match pick {
                Picked::Chosen(paths) => {
                    let mut added = 0usize;
                    for path in paths {
                        if path.is_dir() && !self.create_sources.contains(&path) {
                            self.create_sources.push(path);
                            added += 1;
                        }
                    }
                    if added > 0 {
                        self.toast(format!("已添加 {added} 个文件夹"), ToastTone::Success);
                    }
                }
                Picked::Cancelled => {}
                Picked::Unavailable => {
                    self.toast("当前系统无法显示文件夹选择对话框。", ToastTone::Warning)
                }
            }
        }
        if let Some(pick) = take_pick(ui, FD_CREATE_DEST) {
            match pick {
                Picked::Chosen(paths) => {
                    if let Some(path) = paths.into_iter().next() {
                        self.create_destination =
                            ensure_archive_extension(&display_path(&path), self.create_format);
                    }
                }
                Picked::Cancelled => {}
                Picked::Unavailable => {
                    self.toast("当前系统无法显示保存对话框。", ToastTone::Warning)
                }
            }
        }
    }

    fn handle_dropped(&mut self, ui: &mut Ui<'_>, waker: &Waker, dropped: Vec<PathBuf>) {
        if dropped.is_empty() {
            return;
        }
        if self.page == Page::Browse {
            // The browse page takes any dropped path and reports unreadable
            // archives through its own error bar.
            if let Some(path) = dropped.into_iter().next() {
                self.browse_page.open(path, waker);
            }
            return;
        }
        if self.busy() {
            self.busy_toast();
            return;
        }
        // While the create dialog is open, drops feed its source list; with no
        // dialog open a single archive opens, anything else starts a new
        // archive from the dropped items.
        let create_open = ui.is_dialog_open(DLG_CREATE);
        if !create_open
            && dropped.len() == 1
            && dropped[0].is_file()
            && looks_like_archive(&dropped[0])
        {
            if let Some(path) = dropped.into_iter().next() {
                self.start_list(waker, path, None);
            }
            return;
        }
        let mut added = 0usize;
        for path in dropped {
            if !path.exists() {
                continue;
            }
            if !self.create_sources.contains(&path) {
                self.create_sources.push(path);
                added += 1;
            }
        }
        if added == 0 {
            self.toast("拖入的项目已在来源列表中，或路径不可用。", ToastTone::Info);
            return;
        }
        self.dialog_error = None;
        ui.open_dialog(DLG_CREATE);
        self.toast(
            format!("已添加 {added} 个项目到“新建压缩包”"),
            ToastTone::Success,
        );
    }

    fn handle_effect(&mut self, ui: &mut Ui<'_>, waker: &Waker, effect: Effect) {
        match effect {
            Effect::OpenArchiveDialog => {
                if self.busy() {
                    self.busy_toast();
                    return;
                }
                let directory = self.prefs.open_dir();
                let dialog = FileDialog::open_file()
                    .title("打开压缩包")
                    .directory(directory)
                    .filter("压缩包", OPEN_ARCHIVE_EXTENSIONS);
                ui.show_file_dialog(FD_OPEN, dialog);
            }
            Effect::OpenExtractDialog => {
                if self.busy() {
                    self.busy_toast();
                    return;
                }
                let Some(view) = self.archive.as_ref() else {
                    self.toast("请先打开一个压缩包。", ToastTone::Warning);
                    return;
                };
                let default_dest = default_extract_dest(&view.path, &self.prefs.extract_dir());
                if self.extract_dest.trim().is_empty() {
                    self.extract_dest = display_path(&default_dest);
                }
                self.dialog_error = None;
                self.extract_pass.clear();
                ui.open_dialog(DLG_EXTRACT);
            }
            Effect::OpenCreateDialog => {
                if self.busy() {
                    self.busy_toast();
                    return;
                }
                if self.create_destination.trim().is_empty() {
                    let dir = self.prefs.create_dir();
                    self.create_destination =
                        display_path(&dir.join(suggested_file_name(self.create_format)));
                }
                if !self
                    .formats
                    .iter()
                    .any(|(format, caps)| *format == self.create_format && caps.can_write)
                {
                    self.create_format = self
                        .formats
                        .iter()
                        .find(|(_, caps)| caps.can_write)
                        .map(|(format, _)| *format)
                        .unwrap_or(FormatId::Zip);
                }
                self.dialog_error = None;
                self.create_pass.clear();
                ui.open_dialog(DLG_CREATE);
            }
            Effect::OpenTestDialog => {
                if self.busy() {
                    self.busy_toast();
                    return;
                }
                if self.archive.is_none() {
                    self.toast("请先打开一个压缩包。", ToastTone::Warning);
                    return;
                }
                self.dialog_error = None;
                self.test_pass.clear();
                ui.open_dialog(DLG_TEST);
            }
            Effect::OpenAboutDialog => ui.open_dialog(DLG_ABOUT),
            Effect::ChooseExtractDir => {
                let current = self.extract_dest.trim();
                let current_path = Path::new(current);
                let dir = if !current.is_empty() && current_path.is_dir() {
                    current_path.to_path_buf()
                } else {
                    self.prefs.extract_dir()
                };
                let dialog = FileDialog::open_folder()
                    .title("选择解压到的文件夹")
                    .directory(dir);
                ui.show_file_dialog(FD_EXTRACT_DIR, dialog);
            }
            Effect::AddCreateFiles => {
                let dialog = FileDialog::open_files()
                    .title("选择要压缩的文件")
                    .directory(self.prefs.create_dir());
                ui.show_file_dialog(FD_CREATE_FILES, dialog);
            }
            Effect::AddCreateFolder => {
                let dialog = FileDialog::open_folder()
                    .title("选择要压缩的文件夹")
                    .directory(self.prefs.create_dir());
                ui.show_file_dialog(FD_CREATE_FOLDER, dialog);
            }
            Effect::ClearCreateSources => self.create_sources.clear(),
            Effect::RemoveCreateSource(index) => {
                if index < self.create_sources.len() {
                    self.create_sources.remove(index);
                }
            }
            Effect::ChooseCreateDest => {
                let trimmed = self.create_destination.trim();
                let parent = Path::new(trimmed)
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty() && p.is_dir())
                    .map(|p| p.to_path_buf());
                let dir = parent.unwrap_or_else(|| self.prefs.create_dir());
                let existing_name = Path::new(trimmed)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let file_name = if existing_name.is_empty() {
                    suggested_file_name(self.create_format)
                } else {
                    existing_name
                };
                let dialog = FileDialog::save_file()
                    .title("保存压缩包")
                    .directory(dir)
                    .file_name(file_name)
                    .filter(
                        format!("{} 压缩包", format_label(self.create_format)),
                        save_filter_extensions(self.create_format),
                    );
                ui.show_file_dialog(FD_CREATE_DEST, dialog);
            }
            Effect::FormatChanged => {
                self.create_destination =
                    retarget_archive_extension(&self.create_destination, self.create_format);
            }
            Effect::StartExtract => self.start_extract(ui, waker),
            Effect::StartCreate => self.start_create(ui, waker),
            Effect::StartTest => self.start_test(ui, waker),
            Effect::CancelJob => {
                if let Some(job) = self.job.as_mut()
                    && job.can_cancel
                    && !job.cancelling
                {
                    job.token.cancel();
                    job.cancelling = true;
                    let title = job.title;
                    self.status = format!("正在取消{title}…");
                    self.progress_text = format!("正在取消{title}…");
                }
            }
            Effect::SubmitPendingPassword => {
                if self.busy() {
                    self.busy_toast();
                    return;
                }
                let Some(mut pending) = self.pending_password.take() else {
                    return;
                };
                if pending.input.is_empty() {
                    pending.error = Some("请输入密码。".to_string());
                    self.pending_password = Some(pending);
                    return;
                }
                ui.close_dialog(DLG_PASSWORD);
                self.start_list(waker, pending.archive.clone(), Some(pending.input));
            }
            Effect::CancelPendingPassword => {
                self.pending_password = None;
                ui.close_dialog(DLG_PASSWORD);
            }
            Effect::CloseDialog(key) => {
                if key == DLG_EXTRACT {
                    self.extract_pass.clear();
                    self.dialog_error = None;
                } else if key == DLG_CREATE {
                    self.create_pass.clear();
                    self.dialog_error = None;
                } else if key == DLG_TEST {
                    self.test_pass.clear();
                    self.dialog_error = None;
                }
                ui.close_dialog(key);
            }
            Effect::PrefsChanged => {
                self.persist_prefs();
                self.browse_page
                    .set_drag_quota_mb(self.prefs.drag_cache_quota_mb);
            }
        }
    }

    fn start_extract(&mut self, ui: &mut Ui<'_>, waker: &Waker) {
        if self.busy() {
            self.busy_toast();
            return;
        }
        let Some(view) = self.archive.as_ref() else {
            self.dialog_error = Some("请先打开一个压缩包。".to_string());
            ui.open_dialog(DLG_EXTRACT);
            return;
        };
        let archive_path = view.path.clone();
        let selected_id = self.selected.and_then(|i| view.ids.get(i).copied());
        let dest_text = self.extract_dest.trim().to_string();
        if dest_text.is_empty() {
            self.dialog_error = Some("请填写解压目标文件夹。".to_string());
            return;
        }
        let destination = PathBuf::from(&dest_text);
        let entries = if self.extract_only_selected {
            match selected_id {
                Some(id) => ExtractEntries::Only(vec![id]),
                None => {
                    self.dialog_error = Some(
                        "请先在条目表中选中要解压的行，或取消勾选“仅解压所选条目”。".to_string(),
                    );
                    return;
                }
            }
        } else {
            ExtractEntries::All
        };
        let password = secret_from_input(&self.extract_pass);
        let request = ExtractRequest {
            archive: archive_path.clone(),
            destination: destination.clone(),
            entries,
            conflict: self.extract_conflict,
            password,
        };
        self.extract_pass.clear();
        self.dialog_error = None;
        self.prefs.last_extract_dir = Some(destination.clone());
        self.persist_prefs();
        ui.close_dialog(DLG_EXTRACT);
        self.start_job(
            waker,
            JobKind::Extract { request },
            JobTag::Extract {
                archive: archive_path,
            },
        );
    }

    fn start_create(&mut self, ui: &mut Ui<'_>, waker: &Waker) {
        if self.busy() {
            self.busy_toast();
            return;
        }
        if self.create_sources.is_empty() {
            self.dialog_error = Some("请至少添加一个要压缩的文件或文件夹。".to_string());
            return;
        }
        let raw_dest = self.create_destination.trim().to_string();
        if raw_dest.is_empty() {
            self.dialog_error = Some("请填写保存路径。".to_string());
            return;
        }
        let destination = PathBuf::from(ensure_archive_extension(&raw_dest, self.create_format));
        self.create_destination = display_path(&destination);
        if destination.exists() && !self.create_overwrite {
            self.dialog_error = Some(format!(
                "目标文件 {} 已存在；勾选“目标文件已存在时覆盖”后再试，或换一个文件名。",
                file_name_of(&destination)
            ));
            return;
        }
        let mut request = CreateRequest::new(
            self.create_sources.clone(),
            destination.clone(),
            self.create_format,
        );
        request.level = self.create_level;
        request.password = secret_from_input(&self.create_pass);
        request.overwrite = self.create_overwrite;
        request.method = MethodChoice::Auto;
        self.create_pass.clear();
        self.dialog_error = None;
        if let Some(parent) = destination.parent()
            && !parent.as_os_str().is_empty()
        {
            self.prefs.last_create_dir = Some(parent.to_path_buf());
        }
        self.persist_prefs();
        ui.close_dialog(DLG_CREATE);
        self.start_job(
            waker,
            JobKind::Create { request },
            JobTag::Create { destination },
        );
    }

    fn start_test(&mut self, ui: &mut Ui<'_>, waker: &Waker) {
        if self.busy() {
            self.busy_toast();
            return;
        }
        let Some(view) = self.archive.as_ref() else {
            self.dialog_error = Some("请先打开一个压缩包。".to_string());
            ui.open_dialog(DLG_TEST);
            return;
        };
        let archive = view.path.clone();
        let password = secret_from_input(&self.test_pass);
        self.test_pass.clear();
        self.dialog_error = None;
        ui.close_dialog(DLG_TEST);
        self.start_job(
            waker,
            JobKind::Test {
                archive: archive.clone(),
                password,
            },
            JobTag::Test { archive },
        );
    }
}

impl DesktopApp {
    /// Fixed navigation rail shown beside every page: brand, page navigation,
    /// and appearance preferences anchored at the foot of the rail.
    fn ui_sidebar(&mut self, ui: &mut Ui<'_>, effects: &mut Vec<Effect>) {
        let brand_icon = self.brand_icon.clone();
        let theme = ui.theme();
        ui.container(
            Style::column()
                .w(232.0)
                .h_fill()
                .gap(4.0)
                .p(16.0)
                .bg(theme.muted),
        )
        .children(|ui| {
            ui.container(Style::row().w_fill().gap(10.0).items_center().pb(10.0))
                .children(|ui| {
                    ui.image(&brand_icon).size(28, 28).alt("Tuckvyn 图标");
                    ui.container(Style::column().gap(2.0).min_w(0.0))
                        .children(|ui| {
                            ui.heading("Tuckvyn");
                            ui.text("压缩管理器").text_sm().muted();
                        });
                });
            ui.sidebar_label("工作区");
            for page in Page::ALL {
                ui.sidebar_item(&mut self.page, page, page.label())
                    .icon(page.icon());
            }
            ui.spacer();
            ui.sidebar_label("外观");
            let theme_options = [
                (ThemeMode::System, "跟随系统"),
                (ThemeMode::Light, "浅色"),
                (ThemeMode::Dark, "深色"),
            ];
            if ui.select(&mut self.prefs.theme, &theme_options).changed() {
                ui.set_appearance(self.prefs.theme.to_appearance());
                effects.push(Effect::PrefsChanged);
            }
            ui.text(format!("Tuckvyn {}", self.about.version))
                .text_sm()
                .muted();
        });
    }

    /// Page title with its subtitle on the left and page-level actions on the
    /// right. The manager toolbar lives here so its position never shifts
    /// between pages; pages without actions keep the same header height.
    fn ui_page_header(&mut self, ui: &mut Ui<'_>, effects: &mut Vec<Effect>, busy: bool) {
        ui.container(
            Style::row()
                .w_fill()
                .gap(8.0)
                .items_center()
                .px(20.0)
                .py(14.0),
        )
        .children(|ui| {
            ui.container(Style::column().gap(2.0)).children(|ui| {
                ui.title(self.page.label());
                ui.text(self.page.subtitle()).text_sm().muted();
            });
            ui.spacer();
            if self.page == Page::Manager {
                if ui.button("打开…").primary().disabled(busy).clicked() {
                    effects.push(Effect::OpenArchiveDialog);
                }
                if ui
                    .button("解压…")
                    .disabled(busy || self.archive.is_none())
                    .clicked()
                {
                    effects.push(Effect::OpenExtractDialog);
                }
                if ui.button("新建…").disabled(busy).clicked() {
                    effects.push(Effect::OpenCreateDialog);
                }
                if ui
                    .button("测试")
                    .disabled(busy || self.archive.is_none())
                    .clicked()
                {
                    effects.push(Effect::OpenTestDialog);
                }
                if ui.button("关于").clicked() {
                    effects.push(Effect::OpenAboutDialog);
                }
            }
        });
    }
}

impl App for DesktopApp {
    fn update(&mut self, app: &mut AppControl<'_>) {
        // Runs when a Waker wakes the app (the worker calls it after every
        // message), so this is where background results become UI state.
        self.drain_events();
        self.browse_page.drain();
        self.plugins_page.drain();
        if app.windows().is_empty() {
            app.quit();
        }
    }

    fn ui(&mut self, ui: &mut Ui<'_>) {
        // Safety net: also pick up messages if a wake-up was coalesced with a
        // repaint that arrived before `update()`.
        self.drain_events();
        self.browse_page.drain();
        self.plugins_page.drain();
        let requests: Vec<UiRequest> = std::mem::take(&mut self.pending_ui);
        for request in requests {
            apply_ui_request(ui, request);
        }
        let waker = ui.waker();
        self.handle_filedialogs(ui, &waker);
        let dropped: Vec<PathBuf> = ui.dropped_files().to_vec();
        self.handle_dropped(ui, &waker, dropped);

        let mut effects: Vec<Effect> = Vec::new();
        let busy = self.job.is_some();
        let writable_formats: Vec<FormatId> = self
            .formats
            .iter()
            .filter(|(_, caps)| caps.can_write)
            .map(|(format, _)| *format)
            .collect();

        let theme = ui.theme();
        // ---------- app shell: navigation rail + page column ----------
        ui.container(Style::row().w_fill().h_fill().bg(theme.background))
            .children(|ui| {
                self.ui_sidebar(ui, &mut effects);
                ui.container(Style::column().w_fill().h_fill())
                    .children(|ui| {
                        self.ui_page_header(ui, &mut effects, busy);
                        ui.separator();
                        ui.container(
                            Style::column()
                                .w_fill()
                                .h_fill()
                                .gap(10.0)
                                .padding(Edges::all(20.0)),
                        )
                        .children(|ui| {
                            if self.page == Page::Browse {
                                self.browse_page.ui(ui, &self.prefs.extract_dir());
                            } else if self.page == Page::Plugins {
                                self.plugins_page.ui(ui);
                            } else {
                                // ---------- manager page ----------
                // Archive summary or hint.
                let t = ui.theme();
                match self.archive.as_ref() {
                    Some(view) => {
                        ui.container(
                            Style::row()
                                .w_fill()
                                .gap(10.0)
                                .items_center()
                                .px(14.0)
                                .py(10.0)
                                .bg(t.surface)
                                .border(1, t.border)
                                .rounded(t.radius),
                        )
                        .children(|ui| {
                            ui.icon(IconName::FileArchive)
                                .size(18.0)
                                .text_color(t.accent);
                            ui.container(Style::column().gap(2.0).min_w(0.0))
                                .children(|ui| {
                                    ui.text(&view.file_name).font_semibold().truncate();
                                    ui.text(format!(
                                        "{} · {}",
                                        display_path(&view.path),
                                        view.summary()
                                    ))
                                    .text_sm()
                                    .muted()
                                    .truncate();
                                });
                        });
                    }
                    None => {
                        ui.text("拖入压缩包即可打开；拖入其他文件或文件夹可新建压缩包。")
                            .text_sm()
                            .muted();
                    }
                }

                // Entry table (or empty state).
                ui.container(Style::column().w_fill().h_fill())
                    .children(|ui| {
                        if let Some(view) = self.archive.as_ref() {
                            let columns = [
                                TableColumn::new("名称").w_fill(),
                                TableColumn::new("大小").w(110).align(Align::End),
                                TableColumn::new("压缩后").w(110).align(Align::End),
                                TableColumn::new("方法").w(100),
                                TableColumn::new("加密").w(96).align(Align::Center),
                            ];
                            if view.rows.is_empty() {
                                ui.container(
                                    Style::column()
                                        .w_fill()
                                        .h_fill()
                                        .gap(6.0)
                                        .items_center()
                                        .justify_center(),
                                )
                                .children(|ui| {
                                    ui.text("这个压缩包中没有条目。").font_semibold();
                                    ui.text(view.file_name.to_string()).text_sm().muted();
                                });
                            } else {
                                let mut selected = self.selected;
                                let rows = &view.rows;
                                let _ = ui
                                    .table(&columns, rows.len())
                                    .h_fill()
                                    .selected(&mut selected)
                                    .show(|row, index| {
                                        if let Some(entry) = rows.get(index) {
                                            row.text(&entry.name).truncate();
                                            row.text(&entry.size).tabular_nums(true);
                                            row.text(&entry.compressed).tabular_nums(true);
                                            row.text(&entry.method);
                                            row.text(&entry.encrypted);
                                        }
                                    });
                                self.selected = selected.filter(|i| *i < view.rows.len());
                                if let Some(index) = self.selected
                                    && let Some(entry) = view.rows.get(index)
                                {
                                    ui.text(entry.detail()).text_sm().muted();
                                }
                            }
                        } else {
                            ui.container(
                                Style::column()
                                    .w_fill()
                                    .h_fill()
                                    .gap(8.0)
                                    .items_center()
                                    .justify_center(),
                            )
                            .children(|ui| {
                                ui.empty("尚未打开压缩包")
                                    .icon(IconName::FileArchive)
                                    .description("点击“打开…”选择压缩包，或把压缩包拖入窗口。")
                                    .children(|ui| {
                                        if ui
                                            .button("打开压缩包…")
                                            .primary()
                                            .disabled(busy)
                                            .clicked()
                                        {
                                            effects.push(Effect::OpenArchiveDialog);
                                        }
                                    });
                            });
                        }
                    });

                // Progress row (only while a job runs).
                let job_title = self.job.as_ref().map(|job| job.title);
                if let Some(title) = job_title {
                    ui.container(Style::row().w_fill().gap(8.0).items_center())
                        .children(|ui| {
                            ui.text(format!("{title}…")).text_sm();
                            let fraction = self.progress.as_ref().and_then(progress_fraction);
                            ui.progress(fraction).w_fill();
                            let cancel_disabled = self
                                .job
                                .as_ref()
                                .is_some_and(|job| job.cancelling || !job.can_cancel);
                            let cancel_label =
                                if self.job.as_ref().is_some_and(|job| job.cancelling) {
                                    "正在取消…"
                                } else {
                                    "取消"
                                };
                            if ui
                                .button(cancel_label)
                                .small()
                                .disabled(cancel_disabled)
                                .clicked()
                            {
                                effects.push(Effect::CancelJob);
                            }
                        });
                    if !self.progress_text.is_empty() {
                        ui.text(&self.progress_text).text_sm().muted();
                    }
                }

                // Last result text.
                if !self.last_result.is_empty() {
                    let t = ui.theme();
                    ui.container(
                        Style::column()
                            .w_fill()
                            .gap(2.0)
                            .px(12.0)
                            .py(8.0)
                            .bg(t.surface)
                            .border(1, t.border)
                            .rounded(t.radius),
                    )
                    .children(|ui| {
                        ui.text("最近结果").text_sm().muted();
                        ui.text(&self.last_result).text_sm();
                    });
                }

                // Status line.
                ui.text(&self.status).text_sm().muted();
                            }
                        });
                    });
            });

        // Page-specific dialogs (browse password prompt).
        self.browse_page.dialogs(ui, &self.prefs.extract_dir());

        // ---------- dialogs ----------
        // Each dialog closure runs only while the dialog is open (or fading).
        let _ = ui.dialog(DLG_EXTRACT).title("解压压缩包").children(|ui| {
            if let Some(view) = self.archive.as_ref() {
                ui.text(format!("来源：{}", display_path(&view.path)))
                    .text_sm()
                    .muted();
            }
            ui.text("解压到").text_sm();
            ui.container(Style::row().w_fill().gap(8.0).items_center())
                .children(|ui| {
                    if ui
                        .text_input(&mut self.extract_dest)
                        .w_fill()
                        .placeholder("目标文件夹路径")
                        .submitted()
                    {
                        effects.push(Effect::StartExtract);
                    }
                    if ui.button("浏览…").small().clicked() {
                        effects.push(Effect::ChooseExtractDir);
                    }
                });
            let _ = ui
                .checkbox(&mut self.extract_only_selected, "仅解压所选条目")
                .changed();
            if self.extract_only_selected {
                let selected_name = self.selected.and_then(|i| {
                    self.archive
                        .as_ref()
                        .and_then(|v| v.rows.get(i).map(|r| r.name.clone()))
                });
                match selected_name {
                    Some(name) => {
                        ui.text(format!("所选条目：{name}")).text_sm().muted();
                    }
                    None => {
                        ui.text("尚未在条目表中选中行。").text_sm().muted();
                    }
                }
            }
            ui.text("冲突处理").text_sm();
            let conflict_options = [
                (ConflictPolicy::Fail, "保留已有文件（不覆盖）"),
                (ConflictPolicy::Overwrite, "覆盖已有文件"),
                (ConflictPolicy::Rename, "自动重命名新文件"),
            ];
            ui.select(&mut self.extract_conflict, &conflict_options);
            ui.text("密码（仅加密压缩包需要，可留空）").text_sm();
            if ui
                .text_input(&mut self.extract_pass)
                .password()
                .revealable()
                .w_fill()
                .placeholder("密码")
                .submitted()
            {
                effects.push(Effect::StartExtract);
            }
            if let Some(error) = self.dialog_error.as_deref() {
                ui.container(Style::row().w_fill().gap(6.0).items_center())
                    .children(|ui| {
                        ui.badge("错误").danger();
                        ui.text(error);
                    });
            }
            ui.container(Style::row().w_fill().gap(8.0).items_center().justify_end())
                .children(|ui| {
                    if ui.button("取消").clicked() {
                        effects.push(Effect::CloseDialog(DLG_EXTRACT));
                    }
                    if ui.button("开始解压").primary().disabled(busy).clicked() {
                        effects.push(Effect::StartExtract);
                    }
                });
        });

        let _ = ui.dialog(DLG_CREATE).title("新建压缩包").children(|ui| {
            ui.text("要压缩的文件和文件夹").text_sm();
            let mut remove_index: Option<usize> = None;
            if self.create_sources.is_empty() {
                ui.text("尚未添加。点击下方按钮添加文件或文件夹，也可以直接拖入窗口。")
                    .text_sm()
                    .muted();
            } else {
                for (index, source) in self.create_sources.iter().enumerate() {
                    if index >= 8 {
                        ui.text(format!("… 另有 {} 个项目", self.create_sources.len() - 8))
                            .text_sm()
                            .muted();
                        break;
                    }
                    let label = display_path(source);
                    ui.container(Style::row().w_fill().gap(8.0).items_center())
                        .children(|ui| {
                            ui.text(label).text_sm().truncate().w_fill();
                            if ui.button("移除").small().clicked() {
                                remove_index = Some(index);
                            }
                        });
                }
            }
            if let Some(index) = remove_index {
                effects.push(Effect::RemoveCreateSource(index));
            }
            ui.container(Style::row().w_fill().gap(8.0).items_center())
                .children(|ui| {
                    if ui.button("添加文件…").small().clicked() {
                        effects.push(Effect::AddCreateFiles);
                    }
                    if ui.button("添加文件夹…").small().clicked() {
                        effects.push(Effect::AddCreateFolder);
                    }
                    if !self.create_sources.is_empty() && ui.button("清空列表").small().clicked()
                    {
                        effects.push(Effect::ClearCreateSources);
                    }
                });
            ui.text("保存为").text_sm();
            ui.container(Style::row().w_fill().gap(8.0).items_center())
                .children(|ui| {
                    if ui
                        .text_input(&mut self.create_destination)
                        .w_fill()
                        .placeholder("压缩包保存路径")
                        .submitted()
                    {
                        effects.push(Effect::StartCreate);
                    }
                    if ui.button("浏览…").small().clicked() {
                        effects.push(Effect::ChooseCreateDest);
                    }
                });
            ui.text("格式").text_sm();
            let format_options: Vec<(FormatId, &'static str)> = writable_formats
                .iter()
                .map(|format| (*format, format_label(*format)))
                .collect();
            if !format_options.is_empty()
                && ui
                    .select(&mut self.create_format, &format_options)
                    .changed()
            {
                effects.push(Effect::FormatChanged);
            }
            ui.text("压缩级别").text_sm();
            ui.select(&mut self.create_level, LEVEL_OPTIONS);
            ui.text("密码（可选，加密格式才支持）").text_sm();
            ui.text_input(&mut self.create_pass)
                .password()
                .revealable()
                .w_fill()
                .placeholder("留空表示不加密");
            let _ = ui
                .checkbox(&mut self.create_overwrite, "目标文件已存在时覆盖")
                .changed();
            if let Some(error) = self.dialog_error.as_deref() {
                ui.container(Style::row().w_fill().gap(6.0).items_center())
                    .children(|ui| {
                        ui.badge("错误").danger();
                        ui.text(error);
                    });
            }
            ui.container(Style::row().w_fill().gap(8.0).items_center().justify_end())
                .children(|ui| {
                    if ui.button("取消").clicked() {
                        effects.push(Effect::CloseDialog(DLG_CREATE));
                    }
                    if ui.button("创建").primary().disabled(busy).clicked() {
                        effects.push(Effect::StartCreate);
                    }
                });
        });

        let _ = ui.dialog(DLG_TEST).title("测试压缩包").children(|ui| {
            if let Some(view) = self.archive.as_ref() {
                ui.text(format!(
                    "将完整校验 {}（{}）。",
                    view.file_name,
                    display_path(&view.path)
                ))
                .text_sm()
                .muted();
            }
            ui.text("密码（加密压缩包需要，可留空）").text_sm();
            if ui
                .text_input(&mut self.test_pass)
                .password()
                .revealable()
                .w_fill()
                .placeholder("密码")
                .submitted()
            {
                effects.push(Effect::StartTest);
            }
            if let Some(error) = self.dialog_error.as_deref() {
                ui.container(Style::row().w_fill().gap(6.0).items_center())
                    .children(|ui| {
                        ui.badge("错误").danger();
                        ui.text(error);
                    });
            }
            ui.container(Style::row().w_fill().gap(8.0).items_center().justify_end())
                .children(|ui| {
                    if ui.button("取消").clicked() {
                        effects.push(Effect::CloseDialog(DLG_TEST));
                    }
                    if ui.button("开始测试").primary().disabled(busy).clicked() {
                        effects.push(Effect::StartTest);
                    }
                });
        });

        // Password prompt for encrypted archives.
        if self.pending_password.is_some() {
            let _ = ui.dialog(DLG_PASSWORD).title("输入密码").children(|ui| {
                if let Some(pending) = self.pending_password.as_mut() {
                    ui.text(format!(
                        "{} 已加密，请输入密码。",
                        file_name_of(&pending.archive)
                    ))
                    .text_sm()
                    .muted();
                    if ui
                        .text_input(&mut pending.input)
                        .password()
                        .revealable()
                        .w_fill()
                        .autofocus()
                        .placeholder("密码")
                        .submitted()
                    {
                        effects.push(Effect::SubmitPendingPassword);
                    }
                    if let Some(error) = pending.error.as_deref() {
                        ui.container(Style::row().w_fill().gap(6.0).items_center())
                            .children(|ui| {
                                ui.badge("错误").danger();
                                ui.text(error);
                            });
                    }
                }
                ui.container(Style::row().w_fill().gap(8.0).items_center().justify_end())
                    .children(|ui| {
                        if ui.button("取消").clicked() {
                            effects.push(Effect::CancelPendingPassword);
                        }
                        if ui.button("确定").primary().clicked() {
                            effects.push(Effect::SubmitPendingPassword);
                        }
                    });
            });
            if ui.dialog_dismissed(DLG_PASSWORD) {
                self.pending_password = None;
            }
        }

        // About dialog.
        let about = &self.about;
        let _ = ui.dialog(DLG_ABOUT).title("关于 Tuckvyn").children(|ui| {
            ui.text(format!("{PRODUCT_NAME} 桌面版 {}", about.version))
                .font_semibold();
            ui.text(format!(
                "codec_mode：{}（{}）",
                about.codec_mode, about.codec_mode_hint
            ))
            .text_sm()
            .muted();
            ui.text("编解码能力").text_sm().font_semibold();
            ui.text(format!("支持：{}", about.supported)).text_sm();
            if !about.missing.is_empty() {
                ui.text(format!("不支持：{}", about.missing))
                    .text_sm()
                    .muted();
            }
            ui.text(format!("后端：{}", about.backends))
                .text_sm()
                .muted();
            ui.text("格式能力").text_sm().font_semibold();
            for line in &about.formats {
                ui.text(line).text_sm();
            }
            ui.container(Style::row().w_fill().gap(8.0).justify_end())
                .children(|ui| {
                    if ui.button("关闭").primary().clicked() {
                        effects.push(Effect::CloseDialog(DLG_ABOUT));
                    }
                });
        });

        // A dismissed (Escape / scrim) form dialog clears its transient error
        // and typed passwords.
        if ui.dialog_dismissed(DLG_EXTRACT)
            || ui.dialog_dismissed(DLG_CREATE)
            || ui.dialog_dismissed(DLG_TEST)
        {
            self.dialog_error = None;
            self.extract_pass.clear();
            self.create_pass.clear();
            self.test_pass.clear();
        }

        // ---------- apply effects ----------
        for effect in effects {
            self.handle_effect(ui, &waker, effect);
        }
    }

    fn close_requested(&mut self, _window: Window) -> bool {
        self.persist_prefs();
        true
    }
}

impl Default for DesktopApp {
    fn default() -> Self {
        Self::new()
    }
}

/// Apply a UI request queued from state code. Toasts are shown by dropping
/// the configured toast handle at the end of the statement.
fn apply_ui_request(ui: &mut Ui<'_>, request: UiRequest) {
    match request {
        UiRequest::OpenDialog(key) => ui.open_dialog(key),
        UiRequest::Toast { title, tone } => match tone {
            ToastTone::Info => {
                ui.toast(title).primary();
            }
            ToastTone::Success => {
                ui.toast(title).success();
            }
            ToastTone::Warning => {
                ui.toast(title).warning();
            }
            ToastTone::Danger => {
                ui.toast(title).danger();
            }
        },
    }
}

fn take_pick(ui: &Ui<'_>, key: &'static str) -> Option<Picked> {
    ui.file_dialog_outcome(key).map(|outcome| match outcome {
        FileDialogOutcome::Chosen(paths) => Picked::Chosen(paths.to_vec()),
        FileDialogOutcome::Cancelled => Picked::Cancelled,
        FileDialogOutcome::Unavailable => Picked::Unavailable,
        _ => Picked::Cancelled,
    })
}

/// Append the format's first extension when the path has no extension.
fn ensure_archive_extension(dest: &str, format: FormatId) -> String {
    let mut path = PathBuf::from(dest);
    if path.extension().is_none()
        && let Some(ext) = save_filter_extensions(format).first()
    {
        path.set_extension(ext);
    }
    display_path(&path)
}

/// Enumerate formats for the about panel and the create dialog. The format
/// registry is created lazily and may be incomplete in a partial build; a
/// panic there (e.g. an unimplemented registry stub) must not prevent the
/// window from opening, so it degrades to "no formats".
pub(crate) fn formats_or_fallback(service: &ArchiveService) -> Vec<(FormatId, FormatCapabilities)> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| service.formats())).unwrap_or_default()
}

/// Replace the extension when the current one is missing or looks like an
/// archive extension; other custom extensions are kept.
fn retarget_archive_extension(dest: &str, format: FormatId) -> String {
    let trimmed = dest.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut path = PathBuf::from(trimmed);
    let current = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase());
    let is_archive_ext = current.as_deref().is_some_and(|ext| {
        OPEN_ARCHIVE_EXTENSIONS
            .iter()
            .any(|known| known.eq_ignore_ascii_case(ext))
            || save_filter_extensions(format)
                .iter()
                .any(|known| known.eq_ignore_ascii_case(ext))
    });
    if (current.is_none() || is_archive_ext)
        && let Some(ext) = save_filter_extensions(format).first()
    {
        path.set_extension(ext);
    }
    display_path(&path)
}

fn build_about(formats: &[(FormatId, FormatCapabilities)]) -> AboutInfo {
    let caps = codec_caps();
    let checks: [(&str, bool); 15] = [
        ("Deflate 解压", caps.deflate && caps.deflate_decode),
        ("Deflate 压缩", caps.can_deflate_encode()),
        ("Zstd 压缩", caps.can_zstd_encode()),
        ("Zstd 解压", caps.zstd_decode),
        ("LZMA 压缩", caps.lzma_encode),
        ("LZMA 解压", caps.lzma_decode),
        ("XZ", caps.xz),
        ("Bzip2", caps.bzip2),
        ("Brotli 压缩", caps.brotli_encode),
        ("Brotli 解压", caps.brotli_decode),
        ("LZ4", caps.lz4),
        ("AES 加密", caps.aes),
        ("ZipCrypto 加密", caps.zipcrypto),
        ("并行压缩", caps.parallel_encode),
        ("并行解压", caps.parallel_decode),
    ];
    let supported = checks
        .iter()
        .filter(|(_, on)| *on)
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join("、");
    let missing = checks
        .iter()
        .filter(|(_, on)| !*on)
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join("、");
    let backends = if caps.backend_ids.is_empty() {
        "（未提供）".to_string()
    } else {
        caps.backend_ids.join("、")
    };
    let mut format_lines = Vec::new();
    if formats.is_empty() {
        format_lines.push("（当前构建未注册任何格式，格式能力暂不可用）".to_string());
    }
    for (format, cap) in formats {
        format_lines.push(format!(
            "{}：读取 {}，写入 {}",
            format_label(*format),
            flag_label(cap.can_read),
            flag_label(cap.can_write)
        ));
        let read = methods_text(cap.read_methods);
        let write = methods_text(cap.write_methods);
        let extra = [
            cap.supports_solid.then_some("固实"),
            cap.supports_encrypted_headers.then_some("加密头"),
            cap.supports_multi_volume_read.then_some("分卷读取"),
            cap.supports_multi_volume_write.then_some("分卷写入"),
            cap.supports_parallel_entries.then_some("并行条目"),
            cap.supports_raw_copy.then_some("原始复制"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("、");
        let mut line = format!("  读取方法：{}；写入方法：{}", read, write);
        if !extra.is_empty() {
            line.push_str(&format!("；{extra}"));
        }
        format_lines.push(line);
    }
    AboutInfo {
        version: env!("CARGO_PKG_VERSION"),
        codec_mode: codec_mode().name().to_string(),
        codec_mode_hint: codec_mode_label(codec_mode().name()),
        supported,
        missing,
        backends,
        formats: format_lines,
    }
}

fn methods_text(methods: &[Method]) -> String {
    if methods.is_empty() {
        "（无）".to_string()
    } else {
        methods
            .iter()
            .map(|method| crate::util::method_label(Some(method.name())))
            .collect::<Vec<_>>()
            .join("、")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    use crate::worker::Notify;

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "tuckvyn-desktop-app-{tag}-{}-{nanos}",
            std::process::id()
        ))
    }

    /// Drive a real background job through the same channel the window uses and
    /// let the UI-thread state machine consume its events, without CPUI.
    fn run_job_headless(app: &mut DesktopApp, id: u64, kind: JobKind, tag: JobTag) {
        let token = CancelToken::new();
        app.job = Some(RunningJob {
            id,
            title: kind.title(),
            tag,
            can_cancel: kind.can_cancel(),
            cancelling: false,
            token: token.clone(),
        });
        spawn_job(id, kind, token, app.tx.clone(), Arc::new(|| {}) as Notify);
        loop {
            let event = app
                .rx
                .recv_timeout(Duration::from_secs(120))
                .expect("background job should finish");
            app.apply_event(event);
            if app.job.is_none() {
                break;
            }
        }
        assert!(
            app.progress.is_none(),
            "progress must be cleared after a job"
        );
    }

    fn find_file(root: &Path, name: &str) -> Option<PathBuf> {
        for entry in std::fs::read_dir(root).ok()?.flatten() {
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
    fn real_zip_jobs_drive_ui_state_through_worker_channel() {
        let dir = temp_dir("roundtrip");
        let src = dir.join("src");
        std::fs::create_dir_all(src.join("nested")).expect("create source tree");
        std::fs::write(src.join("a.txt"), b"hello tuckvyn").expect("write a.txt");
        std::fs::write(src.join("nested").join("b.txt"), b"second file").expect("write b.txt");
        let archive = dir.join("out.zip");
        let dest = dir.join("out");

        let mut app = DesktopApp::new();
        // The real format layer is linked in now: startup must enumerate it.
        assert!(
            app.formats
                .iter()
                .any(|(id, caps)| *id == FormatId::Zip && caps.can_write && caps.can_read),
            "startup formats: {:?}",
            app.formats.iter().map(|(id, _)| *id).collect::<Vec<_>>()
        );
        assert!(app.about.formats.iter().any(|line| line.starts_with("ZIP")));
        assert!(
            !app.about
                .formats
                .iter()
                .any(|line| line.contains("未注册任何格式")),
            "about formats: {:?}",
            app.about.formats
        );

        // create -> Created -> status/last_result updated by the UI thread
        let mut request = CreateRequest::new(vec![src.clone()], &archive, FormatId::Zip);
        request.method = MethodChoice::Auto;
        request.level = CompressionLevel::Fast;
        run_job_headless(
            &mut app,
            1,
            JobKind::Create { request },
            JobTag::Create {
                destination: archive.clone(),
            },
        );
        assert!(
            archive.is_file(),
            "create should produce a real archive: {} / {}",
            app.status,
            app.last_result
        );
        assert!(app.job.is_none());
        assert!(
            app.status.contains("已新建压缩包"),
            "status: {}",
            app.status
        );
        assert!(
            app.last_result.contains("已创建 out.zip"),
            "result: {}",
            app.last_result
        );
        assert!(matches!(
            app.pending_ui.last(),
            Some(UiRequest::Toast {
                tone: ToastTone::Success,
                ..
            })
        ));

        // list -> Listed -> table rows populated
        run_job_headless(
            &mut app,
            2,
            JobKind::List {
                archive: archive.clone(),
                password: None,
            },
            JobTag::List {
                archive: archive.clone(),
            },
        );
        let view = app.archive.as_ref().expect("listed archive is shown");
        assert_eq!(view.path, archive);
        assert!(view.entry_count >= 2, "entries: {}", view.entry_count);
        assert!(
            view.rows.iter().any(|row| row.name.ends_with("a.txt")),
            "rows: {:?}",
            view.rows.iter().map(|row| &row.name).collect::<Vec<_>>()
        );
        assert!(app.selected.is_none());
        assert!(app.status.contains("已打开"), "status: {}", app.status);
        assert!(matches!(
            app.pending_ui.last(),
            Some(UiRequest::Toast {
                tone: ToastTone::Success,
                ..
            })
        ));

        // extract -> Extracted -> real files on disk and a summary in the UI
        run_job_headless(
            &mut app,
            3,
            JobKind::Extract {
                request: ExtractRequest::all(&archive, &dest),
            },
            JobTag::Extract {
                archive: archive.clone(),
            },
        );
        assert!(
            app.status.starts_with("解压完成"),
            "status: {} / {}",
            app.status,
            app.last_result
        );
        assert!(
            app.last_result.contains("已解压到"),
            "result: {}",
            app.last_result
        );
        let extracted = find_file(&dest, "a.txt").expect("a.txt extracted to disk");
        assert_eq!(
            std::fs::read(extracted).expect("read extracted file"),
            b"hello tuckvyn"
        );

        // test -> Tested -> success summary
        run_job_headless(
            &mut app,
            4,
            JobKind::Test {
                archive: archive.clone(),
                password: None,
            },
            JobTag::Test {
                archive: archive.clone(),
            },
        );
        assert!(
            app.status.contains("测试通过"),
            "status: {} / {}",
            app.status,
            app.last_result
        );
        assert!(app.last_result.contains("测试通过"));
        assert!(matches!(
            app.pending_ui.last(),
            Some(UiRequest::Toast {
                tone: ToastTone::Success,
                ..
            })
        ));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn encrypted_zip_prompts_for_password_and_reports_wrong_password() {
        let dir = temp_dir("password");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let src = dir.join("secret.txt");
        std::fs::write(&src, b"top secret payload").expect("write secret.txt");
        let archive = dir.join("locked.zip");

        let mut app = DesktopApp::new();
        let password = "pw-tuckvyn-123";
        let mut request = CreateRequest::new(vec![src.clone()], &archive, FormatId::Zip);
        request.password = secret_from_input(password);
        run_job_headless(
            &mut app,
            1,
            JobKind::Create { request },
            JobTag::Create {
                destination: archive.clone(),
            },
        );
        assert!(
            archive.is_file(),
            "encrypted create failed: {} / {}",
            app.status,
            app.last_result
        );

        // ZIP metadata is readable without the password: listing an encrypted
        // archive succeeds and the table marks the encrypted entries.
        app.pending_ui.clear();
        run_job_headless(
            &mut app,
            2,
            JobKind::List {
                archive: archive.clone(),
                password: None,
            },
            JobTag::List {
                archive: archive.clone(),
            },
        );
        let view = app.archive.as_ref().unwrap_or_else(|| {
            panic!(
                "encrypted list failed: {} / {}",
                app.status, app.last_result
            )
        });
        assert!(
            view.encrypted_count >= 1,
            "encrypted rows: {} ({})",
            view.encrypted_count,
            app.last_result
        );
        assert!(
            view.rows.iter().any(|row| !row.encrypted.is_empty()),
            "encrypted column should mark the entry: {:?}",
            view.rows
                .iter()
                .map(|row| &row.encrypted)
                .collect::<Vec<_>>()
        );
        assert!(app.status.contains("已打开"), "status: {}", app.status);
        assert!(app.pending_password.is_none());
        assert!(
            !app.pending_ui
                .iter()
                .any(|request| matches!(request, UiRequest::OpenDialog(DLG_PASSWORD)))
        );

        // Extracting with a wrong password fails cleanly and re-opens the
        // extract form with a clear "wrong password" note.
        app.pending_ui.clear();
        app.dialog_error = None;
        let wrong_dest = dir.join("out-wrong");
        let wrong_request = ExtractRequest {
            archive: archive.clone(),
            destination: wrong_dest.clone(),
            entries: ExtractEntries::All,
            conflict: ConflictPolicy::Fail,
            password: secret_from_input("definitely-wrong"),
        };
        run_job_headless(
            &mut app,
            3,
            JobKind::Extract {
                request: wrong_request,
            },
            JobTag::Extract {
                archive: archive.clone(),
            },
        );
        assert!(
            app.pending_ui
                .iter()
                .any(|request| matches!(request, UiRequest::OpenDialog(DLG_EXTRACT))),
            "extract dialog should re-open after a password error"
        );
        let dialog_error = app.dialog_error.clone().unwrap_or_default();
        assert!(
            dialog_error.contains("密码不正确"),
            "dialog error should explain the wrong password: {dialog_error}"
        );
        assert!(app.status.contains("操作失败"), "status: {}", app.status);
        assert!(
            !wrong_dest.join("secret.txt").exists(),
            "a wrong password must not write plaintext"
        );
        assert!(!app.last_result.contains("definitely-wrong"));
        assert!(!app.status.contains("definitely-wrong"));

        // The right password extracts the real content.
        app.pending_ui.clear();
        app.dialog_error = None;
        let ok_dest = dir.join("out-ok");
        let ok_request = ExtractRequest {
            archive: archive.clone(),
            destination: ok_dest.clone(),
            entries: ExtractEntries::All,
            conflict: ConflictPolicy::Fail,
            password: secret_from_input(password),
        };
        run_job_headless(
            &mut app,
            4,
            JobKind::Extract {
                request: ok_request,
            },
            JobTag::Extract {
                archive: archive.clone(),
            },
        );
        assert!(
            app.status.starts_with("解压完成"),
            "encrypted extract failed: {} / {}",
            app.status,
            app.last_result
        );
        let extracted = find_file(&ok_dest, "secret.txt").expect("secret.txt extracted");
        assert_eq!(
            std::fs::read(&extracted).expect("read extracted secret.txt"),
            b"top secret payload"
        );
        assert!(!app.last_result.contains(password));
        assert!(!app.status.contains(password));

        // Testing with a wrong password fails cleanly...
        app.pending_ui.clear();
        app.dialog_error = None;
        run_job_headless(
            &mut app,
            5,
            JobKind::Test {
                archive: archive.clone(),
                password: secret_from_input("still-wrong"),
            },
            JobTag::Test {
                archive: archive.clone(),
            },
        );
        assert!(
            app.pending_ui
                .iter()
                .any(|request| matches!(request, UiRequest::OpenDialog(DLG_TEST))),
            "test dialog should re-open after a password error"
        );
        let dialog_error = app.dialog_error.clone().unwrap_or_default();
        assert!(
            dialog_error.contains("密码不正确"),
            "test dialog error should explain the wrong password: {dialog_error}"
        );
        assert!(app.status.contains("操作失败"), "status: {}", app.status);

        // ...and succeeds with the right password.
        app.pending_ui.clear();
        app.dialog_error = None;
        run_job_headless(
            &mut app,
            6,
            JobKind::Test {
                archive: archive.clone(),
                password: secret_from_input(password),
            },
            JobTag::Test {
                archive: archive.clone(),
            },
        );
        assert!(
            app.status.contains("测试通过"),
            "encrypted test failed: {} / {}",
            app.status,
            app.last_result
        );

        // Archives whose headers cannot be read without a password (the list
        // path returns PasswordRequired) raise the password prompt directly.
        let prompt_dialog_before = app.pending_ui.len();
        app.apply_outcome(
            JobTag::List {
                archive: archive.clone(),
            },
            JobOutcome::Failed {
                error: ArchiveError::PasswordRequired,
                cancelled: false,
                elapsed_ms: 1,
            },
        );
        let pending = app
            .pending_password
            .as_ref()
            .expect("password prompt should be pending");
        assert_eq!(pending.archive, archive);
        assert!(
            pending.error.as_deref().unwrap_or("").contains("密码"),
            "prompt error: {:?}",
            pending.error
        );
        assert!(app.status.contains("需要密码"), "status: {}", app.status);
        assert!(
            app.last_result.contains("打开") && app.last_result.contains("密码"),
            "last_result: {}",
            app.last_result
        );
        assert!(
            app.pending_ui[prompt_dialog_before..]
                .iter()
                .any(|request| matches!(request, UiRequest::OpenDialog(DLG_PASSWORD)))
        );
        // The typed password never reaches the result text or the status line.
        assert!(!app.last_result.contains(password));
        assert!(!app.status.contains(password));

        // A wrong password on the list path re-opens the prompt with a clear note.
        app.pending_ui.clear();
        app.apply_outcome(
            JobTag::List {
                archive: archive.clone(),
            },
            JobOutcome::Failed {
                error: ArchiveError::WrongPassword,
                cancelled: false,
                elapsed_ms: 1,
            },
        );
        let pending = app
            .pending_password
            .as_ref()
            .expect("wrong password should re-open the prompt");
        assert!(
            pending
                .error
                .as_deref()
                .unwrap_or("")
                .contains("密码不正确"),
            "prompt error: {:?}",
            pending.error
        );
        assert!(!app.status.contains("PASSWORD"));
        assert!(!app.last_result.contains("PASSWORD"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_list_shows_error_state_instead_of_panicking() {
        let dir = temp_dir("missing");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let archive = dir.join("does-not-exist.zip");
        let mut app = DesktopApp::new();
        run_job_headless(
            &mut app,
            1,
            JobKind::List {
                archive: archive.clone(),
                password: None,
            },
            JobTag::List { archive },
        );
        assert!(app.archive.is_none());
        assert!(app.job.is_none());
        assert!(app.status.contains("打开失败"), "status: {}", app.status);
        assert!(
            app.last_result.contains("失败"),
            "result: {}",
            app.last_result
        );
        assert!(matches!(
            app.pending_ui.last(),
            Some(UiRequest::Toast {
                tone: ToastTone::Danger,
                ..
            })
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn archive_extension_is_appended_when_missing() {
        let out = ensure_archive_extension("C:\\out\\backup", FormatId::Zip);
        assert_eq!(out, "C:\\out\\backup.zip");
        let out = ensure_archive_extension("C:\\out\\backup", FormatId::TarGz);
        assert_eq!(out, "C:\\out\\backup.tar.gz");
    }

    #[test]
    fn existing_custom_extension_is_kept() {
        assert_eq!(
            ensure_archive_extension("backup.data", FormatId::Zip),
            "backup.data"
        );
        assert_eq!(
            retarget_archive_extension("backup.data", FormatId::SevenZ),
            "backup.data"
        );
    }

    #[test]
    fn archive_extension_is_retargeted_on_format_change() {
        assert_eq!(
            retarget_archive_extension("C:\\out\\backup.zip", FormatId::SevenZ),
            "C:\\out\\backup.7z"
        );
        assert_eq!(
            retarget_archive_extension("C:\\out\\backup.tar.gz", FormatId::Zip),
            "C:\\out\\backup.tar.zip"
        );
        assert_eq!(retarget_archive_extension("   ", FormatId::Zip), "");
        assert_eq!(
            retarget_archive_extension("C:\\out\\backup", FormatId::Zip),
            "C:\\out\\backup.zip"
        );
    }

    #[test]
    fn about_info_reports_codec_mode_and_formats() {
        let about = build_about(&[]);
        assert_eq!(about.version, env!("CARGO_PKG_VERSION"));
        assert!(!about.codec_mode.is_empty());
        assert!(!about.supported.is_empty());
        assert!(!about.formats.is_empty());
        // Even with the format layer still stubbed, enumerating formats for
        // startup must not panic the window open path.
        let service = ArchiveService::new();
        let _formats = formats_or_fallback(&service);
    }

    // ---------- headless rendering smoke test ----------

    /// Minimal PNG writer (8-bit RGB, stored deflate blocks): the desktop shell
    /// has no image encoder dependency, so the smoke test writes its own PNG.
    fn write_png(path: &Path, width: usize, height: usize, rgb: &[u8]) {
        fn crc32(data: &[u8]) -> u32 {
            let mut crc = 0xffff_ffffu32;
            for &byte in data {
                crc ^= byte as u32;
                for _ in 0..8 {
                    crc = if crc & 1 != 0 {
                        (crc >> 1) ^ 0xedb8_8320
                    } else {
                        crc >> 1
                    };
                }
            }
            !crc
        }
        fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            let crc = crc32(&out[start..]);
            out.extend_from_slice(&crc.to_be_bytes());
        }
        assert_eq!(rgb.len(), width * height * 3, "RGB buffer size mismatch");
        let mut out = Vec::new();
        out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&(width as u32).to_be_bytes());
        ihdr.extend_from_slice(&(height as u32).to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit, truecolour RGB
        chunk(&mut out, b"IHDR", &ihdr);
        // Raw scanlines: filter byte 0 followed by RGB triplets.
        let mut raw = Vec::with_capacity(height * (1 + width * 3));
        for y in 0..height {
            raw.push(0);
            raw.extend_from_slice(&rgb[y * width * 3..(y + 1) * width * 3]);
        }
        // zlib stream with stored (uncompressed) deflate blocks.
        let mut z = Vec::with_capacity(raw.len() + raw.len() / 65535 * 5 + 16);
        z.extend_from_slice(&[0x78, 0x01]);
        let mut offset = 0;
        while offset < raw.len() {
            let len = (raw.len() - offset).min(65535);
            let last = offset + len == raw.len();
            z.push(if last { 1 } else { 0 });
            z.extend_from_slice(&(len as u16).to_le_bytes());
            z.extend_from_slice(&(!(len as u16)).to_le_bytes());
            z.extend_from_slice(&raw[offset..offset + len]);
            offset += len;
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &raw {
            a = (a + byte as u32) % 65521;
            b = (b + a) % 65521;
        }
        z.extend_from_slice(&((b << 16) | a).to_be_bytes());
        chunk(&mut out, b"IDAT", &z);
        chunk(&mut out, b"IEND", &[]);
        std::fs::write(path, out).expect("write smoke screenshot");
    }

    /// Convert a CPUI snapshot (0xAARRGGBB pixels) into an RGB PNG file.
    fn snapshot_to_png(path: &Path, snapshot: &cpui::Snapshot) {
        let (width, height) = (snapshot.width as usize, snapshot.height as usize);
        let mut rgb = Vec::with_capacity(width * height * 3);
        for &pixel in &snapshot.pixels {
            rgb.push(((pixel >> 16) & 0xff) as u8);
            rgb.push(((pixel >> 8) & 0xff) as u8);
            rgb.push((pixel & 0xff) as u8);
        }
        write_png(path, width, height, &rgb);
    }

    /// Pump real CPUI frames until `ready` holds (or the frame budget runs out).
    fn pump_until(
        ctx: &mut cpui::Context,
        target: &mut cpui::Offscreen,
        app: &mut DesktopApp,
        mut ready: impl FnMut(&DesktopApp) -> bool,
    ) {
        for _ in 0..300 {
            ctx.frame(target, app);
            if ready(app) {
                // A couple of extra frames so the settled state is painted.
                for _ in 0..3 {
                    ctx.frame(target, app);
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("headless UI did not reach the expected state within the frame budget");
    }

    /// Renders the real browse and plugin pages without a window and writes
    /// PNG screenshots under `target/desktop-smoke/` for visual inspection.
    #[test]
    fn headless_smoke_renders_browse_and_plugins_pages() {
        let dir = temp_dir("smoke");
        let src = dir.join("src");
        std::fs::create_dir_all(src.join("docs")).expect("create smoke source tree");
        std::fs::write(
            src.join("docs").join("readme.txt"),
            "Tuckvyn 归档浏览冒烟测试\n第二行：预览文本内容\nthird line: preview\n",
        )
        .expect("write readme");
        std::fs::write(src.join("hello.txt"), "hello tuckvyn\n").expect("write hello");
        std::fs::write(src.join("notes.txt"), "notes for the smoke archive\n")
            .expect("write notes");
        let archive = dir.join("smoke.zip");

        // Build a real ZIP through the application service.
        let service = ArchiveService::new();
        let token = CancelToken::new();
        let mut request = CreateRequest::new(
            vec![
                src.join("docs"),
                src.join("hello.txt"),
                src.join("notes.txt"),
            ],
            &archive,
            FormatId::Zip,
        );
        request.method = MethodChoice::Auto;
        request.level = CompressionLevel::Fast;
        let mut progress = |_snapshot: &Progress| {};
        service
            .create_archive(&request, &token, &mut progress)
            .expect("create smoke archive");
        assert!(archive.is_file());

        let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("target")
            .join("desktop-smoke");
        std::fs::create_dir_all(&out_dir).expect("create smoke output directory");

        let mut ctx = cpui::Context::new(cpui::Theme::dark());
        let mut target =
            cpui::Offscreen::new(1280.0, 800.0, 1.0).expect("offscreen target with system fonts");

        let mut app = DesktopApp::new();
        let out_dir = &out_dir;
        app.page = Page::Manager;

        // 0a. Manager page without an archive (first-run state).
        pump_until(&mut ctx, &mut target, &mut app, |_| true);
        let manager_empty_png = out_dir.join("manager-empty.png");
        snapshot_to_png(&manager_empty_png, target.snapshot());

        // 0b. Manager page with an opened archive.
        let entries = service
            .list_archive(&archive, None)
            .expect("list smoke archive");
        app.archive = Some(ArchiveView::from_entries(archive.clone(), &entries));
        pump_until(&mut ctx, &mut target, &mut app, |app| app.archive.is_some());
        let manager_open_png = out_dir.join("manager-open.png");
        snapshot_to_png(&manager_open_png, target.snapshot());

        app.page = Page::Browse;

        // 1. Browse page: open the archive and wait for the root listing.
        app.browse_page.open_internal(archive.clone());
        pump_until(&mut ctx, &mut target, &mut app, |app| {
            !app.browse_page.is_loading() && !app.browse_page.listed_entries().is_empty()
        });
        let root_png = out_dir.join("browse-root.png");
        snapshot_to_png(&root_png, target.snapshot());

        // 2. Enter docs/ and preview the text entry through the real API.
        app.browse_page.request_list("docs");
        pump_until(&mut ctx, &mut target, &mut app, |app| {
            !app.browse_page.is_loading()
                && app
                    .browse_page
                    .listed_entries()
                    .iter()
                    .any(|entry| entry.path.ends_with("readme.txt"))
        });
        app.browse_page.request_preview("docs/readme.txt");
        pump_until(&mut ctx, &mut target, &mut app, |app| {
            !app.browse_page.is_preview_loading()
        });
        let preview_png = out_dir.join("browse-preview.png");
        snapshot_to_png(&preview_png, target.snapshot());

        // 3. Plugin page: refresh and wait for the real plugin list.
        app.page = Page::Plugins;
        app.plugins_page.refresh();
        pump_until(&mut ctx, &mut target, &mut app, |app| {
            !app.plugins_page.is_loading() && app.plugins_page.listed().is_some()
        });
        let plugins_png = out_dir.join("plugins.png");
        snapshot_to_png(&plugins_png, target.snapshot());

        // 4. Light appearance of the manager page.
        app.page = Page::Manager;
        let mut light_ctx = cpui::Context::new(crate::view::themes().0);
        pump_until(&mut light_ctx, &mut target, &mut app, |_| true);
        let manager_light_png = out_dir.join("manager-open-light.png");
        snapshot_to_png(&manager_light_png, target.snapshot());

        // 5. Create dialog over the manager page.
        app.page = Page::Manager;
        app.create_sources.push(archive.clone());
        app.pending_ui.push(UiRequest::OpenDialog(DLG_CREATE));
        pump_until(&mut ctx, &mut target, &mut app, |_| true);
        let dialog_png = out_dir.join("dialog-create.png");
        snapshot_to_png(&dialog_png, target.snapshot());

        // 6. Sanity-check the written PNGs: signature, non-trivial size, and
        //    more than one distinct colour (a blank frame would fail).
        for png in [
            &manager_empty_png,
            &manager_open_png,
            &root_png,
            &preview_png,
            &plugins_png,
            &manager_light_png,
            &dialog_png,
        ] {
            let bytes = std::fs::read(png).expect("read smoke screenshot");
            assert_eq!(
                &bytes[..8],
                &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]
            );
            assert!(
                bytes.len() > 50_000,
                "screenshot too small: {} bytes",
                bytes.len()
            );
        }
        let snapshot = target.snapshot();
        let distinct: std::collections::HashSet<u32> = snapshot.pixels.iter().copied().collect();
        assert!(
            distinct.len() > 8,
            "rendered frame looks blank: {} colours",
            distinct.len()
        );
        println!(
            "smoke screenshots: {} | {} | {} | {} | {} | {} | {}",
            manager_empty_png.display(),
            manager_open_png.display(),
            root_png.display(),
            preview_png.display(),
            plugins_png.display(),
            manager_light_png.display(),
            dialog_png.display()
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
