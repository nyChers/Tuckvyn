//! Pure logic behind the archive browser page: path/breadcrumb helpers, entry
//! sorting, preview classification and text decoding, navigation state, the
//! extraction state machine and the password-retry state.
//!
//! Nothing here touches the filesystem or a UI, so every rule can be unit
//! tested without a window or an archive.

use tuckvyn_app::{Phase, Progress};

use crate::api::{ArchiveEntry, ExtractProgress, ExtractSummary};

/// Text previews show at most this many bytes; larger entries are truncated.
pub const TEXT_PREVIEW_LIMIT: usize = 256 * 1024;

/// Image previews refuse entries larger than this many bytes.
pub const IMAGE_PREVIEW_LIMIT: u64 = 64 * 1024 * 1024;

// ---------------------------------------------------------------------------
// Paths and breadcrumbs
// ---------------------------------------------------------------------------

/// Normalize a VFS directory path: no leading/trailing `/`, empty is the root.
pub fn normalize_dir(dir: &str) -> String {
    dir.trim_matches('/').to_string()
}

/// `(label, dir)` pairs from the archive root down to `dir`; the first entry
/// is always the root itself.
pub fn breadcrumbs(dir: &str) -> Vec<(String, String)> {
    let mut out = vec![("根目录".to_string(), String::new())];
    let normalized = normalize_dir(dir);
    if normalized.is_empty() {
        return out;
    }
    let mut acc = String::new();
    for segment in normalized.split('/').filter(|s| !s.is_empty()) {
        if !acc.is_empty() {
            acc.push('/');
        }
        acc.push_str(segment);
        out.push((segment.to_string(), acc.clone()));
    }
    out
}

/// Parent directory of `dir`; `None` at the root.
pub fn parent_dir(dir: &str) -> Option<String> {
    let normalized = normalize_dir(dir);
    if normalized.is_empty() {
        return None;
    }
    Some(match normalized.rsplit_once('/') {
        Some((parent, _)) => parent.to_string(),
        None => String::new(),
    })
}

/// Join a directory and an entry name into a VFS path.
#[allow(dead_code)]
pub fn join_dir(dir: &str, name: &str) -> String {
    let normalized = normalize_dir(dir);
    if normalized.is_empty() {
        name.trim_matches('/').to_string()
    } else {
        format!("{normalized}/{}", name.trim_matches('/'))
    }
}

/// Last path segment of a VFS entry path.
pub fn entry_name(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}

/// Directory part of a VFS entry path (empty for top-level entries).
#[allow(dead_code)]
pub fn entry_parent(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rsplit_once('/') {
        Some((parent, _)) => parent.to_string(),
        None => String::new(),
    }
}

// ---------------------------------------------------------------------------
// Sorting
// ---------------------------------------------------------------------------

/// Sort key for the entry table. Directories always come first, and the sort
/// is ascending on the selected key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortKey {
    #[default]
    Name,
    Size,
    Packed,
    Modified,
}

impl SortKey {
    pub const ALL: [SortKey; 4] = [SortKey::Name, SortKey::Size, SortKey::Packed, SortKey::Modified];

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "名称",
            Self::Size => "大小",
            Self::Packed => "压缩后",
            Self::Modified => "修改时间",
        }
    }
}

/// Sort entries in place: directories first, then by `key` ascending, then by
/// full path (case-insensitive) as a stable tie-breaker.
pub fn sort_entries(entries: &mut [ArchiveEntry], key: SortKey) {
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| match key {
                SortKey::Name => entry_name(&a.path)
                    .to_lowercase()
                    .cmp(&entry_name(&b.path).to_lowercase()),
                SortKey::Size => a.size.unwrap_or(0).cmp(&b.size.unwrap_or(0)),
                SortKey::Packed => a.packed_size.unwrap_or(0).cmp(&b.packed_size.unwrap_or(0)),
                SortKey::Modified => a.modified.unwrap_or(0).cmp(&b.modified.unwrap_or(0)),
            })
            .then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase()))
            .then_with(|| a.path.cmp(&b.path))
    });
}

// ---------------------------------------------------------------------------
// Preview classification / decoding
// ---------------------------------------------------------------------------

/// How an entry is previewed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewKind {
    Text,
    Image,
    /// Not previewable inline: the UI asks the user to extract first.
    Other,
}

fn extension_lower(path: &str) -> String {
    entry_name(path)
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Classify an entry path into a preview kind.
pub fn preview_kind(path: &str) -> PreviewKind {
    match extension_lower(path).as_str() {
        "png" | "jpg" | "jpeg" => PreviewKind::Image,
        "txt" | "text" | "md" | "markdown" | "json" | "toml" | "yaml" | "yml" | "xml" | "csv"
        | "tsv" | "log" | "ini" | "cfg" | "conf" | "html" | "htm" | "css" | "js" | "ts" | "rs"
        | "py" | "c" | "h" | "cpp" | "hpp" | "java" | "go" | "sh" | "bat" | "cmd" | "ps1"
        | "sql" | "tex" | "gitignore" | "env" => PreviewKind::Text,
        _ => PreviewKind::Other,
    }
}

/// Decoded text preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextPreview {
    pub text: String,
    /// `true` when the entry was longer than [`TEXT_PREVIEW_LIMIT`] and only
    /// the first [`TEXT_PREVIEW_LIMIT`] bytes are shown.
    pub truncated: bool,
    /// Bytes actually shown.
    pub shown_bytes: usize,
}

/// Decode `bytes` (the first `TEXT_PREVIEW_LIMIT + 1` bytes of the entry) as
/// UTF-8 text. A cut multi-byte sequence at the limit is dropped instead of
/// being shown as a replacement character.
pub fn decode_text_preview(bytes: &[u8]) -> TextPreview {
    let truncated = bytes.len() > TEXT_PREVIEW_LIMIT;
    let slice = if truncated {
        &bytes[..TEXT_PREVIEW_LIMIT]
    } else {
        bytes
    };
    let text = match std::str::from_utf8(slice) {
        Ok(text) => text.to_string(),
        Err(error) => {
            let valid = error.valid_up_to();
            let end = if error.error_len().is_none() {
                // Incomplete sequence at the very end: drop the partial char.
                valid
            } else {
                // Invalid byte inside the data: keep a lossy rendering of the
                // whole slice so the user still sees something.
                return TextPreview {
                    text: String::from_utf8_lossy(slice).into_owned(),
                    truncated,
                    shown_bytes: slice.len(),
                };
            };
            String::from_utf8_lossy(&slice[..end]).into_owned()
        }
    };
    TextPreview {
        text,
        truncated,
        shown_bytes: slice.len(),
    }
}

/// Format Unix seconds as `YYYY-MM-DD HH:MM:SS` (UTC); `None` or negative
/// values render as an em dash.
pub fn format_unix_time(secs: Option<i64>) -> String {
    let Some(secs) = secs else {
        return "—".to_string();
    };
    if secs < 0 {
        return "—".to_string();
    }
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (hour, minute, second) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
}

// ---------------------------------------------------------------------------
// Browser navigation state
// ---------------------------------------------------------------------------

/// Result of activating (double-clicking / pressing Enter on) an entry.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Activation {
    /// A directory was entered; the caller should list `dir`.
    EnteredDir(String),
    /// A file was selected (and should be previewed).
    SelectedFile(String),
    /// The path is not in the current listing.
    Missing,
}

/// Navigation state of the archive browser: current directory, its sorted
/// listing, and the selected entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrowserNav {
    pub current_dir: String,
    pub entries: Vec<ArchiveEntry>,
    pub selected: Option<String>,
}

impl BrowserNav {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn breadcrumbs(&self) -> Vec<(String, String)> {
        breadcrumbs(&self.current_dir)
    }

    pub fn parent(&self) -> Option<String> {
        parent_dir(&self.current_dir)
    }

    /// Replace the listing of the current directory, sorted by `key`.
    pub fn set_entries(&mut self, mut entries: Vec<ArchiveEntry>, key: SortKey) {
        sort_entries(&mut entries, key);
        self.entries = entries;
        self.selected = None;
    }

    /// Re-sort the current listing in place, keeping the selection if the
    /// selected entry is still present.
    pub fn resort(&mut self, key: SortKey) {
        sort_entries(&mut self.entries, key);
        if let Some(selected) = self.selected.as_deref()
            && !self.entries.iter().any(|entry| entry.path == selected)
        {
            self.selected = None;
        }
    }

    pub fn go_dir(&mut self, dir: &str) {
        self.current_dir = normalize_dir(dir);
        self.entries.clear();
        self.selected = None;
    }

    /// Go to the parent directory; returns `false` at the root.
    #[allow(dead_code)]
    pub fn go_up(&mut self) -> bool {
        match self.parent() {
            Some(parent) => {
                self.go_dir(&parent);
                true
            }
            None => false,
        }
    }

    pub fn selected_entry(&self) -> Option<&ArchiveEntry> {
        let selected = self.selected.as_deref()?;
        self.entries.iter().find(|entry| entry.path == selected)
    }

    /// Select an entry by path (ignored when the path is not listed).
    #[allow(dead_code)]
    pub fn select(&mut self, path: &str) {
        if self.entries.iter().any(|entry| entry.path == path) {
            self.selected = Some(path.to_string());
        }
    }

    /// Double-click / Enter on an entry.
    #[allow(dead_code)]
    pub fn activate(&mut self, path: &str) -> Activation {
        match self.entries.iter().find(|entry| entry.path == path) {
            None => Activation::Missing,
            Some(entry) if entry.is_dir => {
                let dir = entry.path.clone();
                self.go_dir(&dir);
                Activation::EnteredDir(dir)
            }
            Some(_) => {
                self.selected = Some(path.to_string());
                Activation::SelectedFile(path.to_string())
            }
        }
    }

    /// The selected file entry (directories are not extractable as a file).
    pub fn selected_file(&self) -> Option<&ArchiveEntry> {
        self.selected_entry().filter(|entry| !entry.is_dir)
    }
}

/// Paths to extract for the "extract selected" / "extract all" buttons.
/// `whole == true` means every non-directory entry in the current listing.
pub fn extract_paths(entries: &[ArchiveEntry], selected: Option<&str>, whole: bool) -> Vec<String> {
    if whole {
        entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .map(|entry| entry.path.clone())
            .collect()
    } else {
        match selected {
            Some(path) => match entries.iter().find(|entry| entry.path == path) {
                Some(entry) if !entry.is_dir => vec![entry.path.clone()],
                _ => Vec::new(),
            },
            None => Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Extraction state machine
// ---------------------------------------------------------------------------

/// Terminal result of an extraction job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtractOutcome {
    Done(ExtractSummary),
    Failed(String),
    Cancelled,
}

/// Status of the browser's extraction job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtractStatus {
    Running,
    Done(ExtractSummary),
    Failed(String),
    Cancelled,
}

/// State of the browser's extraction job (single entry or all entries).
#[derive(Clone, Debug)]
pub struct ExtractState {
    /// "提取选中：name" or "提取全部（N 项）".
    pub label: String,
    pub status: ExtractStatus,
    pub progress: Progress,
}

impl ExtractState {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            status: ExtractStatus::Running,
            progress: Progress::default(),
        }
    }

    pub fn is_running(&self) -> bool {
        matches!(self.status, ExtractStatus::Running)
    }

    /// Apply a progress snapshot; ignored once the job reached a terminal
    /// status.
    pub fn apply_progress(&mut self, progress: Progress) {
        if self.is_running() {
            self.progress = progress;
        }
    }

    /// Apply the terminal outcome. Returns `false` when the job was no longer
    /// running (stale result) or a cancel already won the race.
    pub fn apply_outcome(&mut self, outcome: ExtractOutcome) -> bool {
        if !self.is_running() {
            return false;
        }
        self.status = match outcome {
            ExtractOutcome::Done(summary) => ExtractStatus::Done(summary),
            ExtractOutcome::Failed(message) => ExtractStatus::Failed(message),
            ExtractOutcome::Cancelled => ExtractStatus::Cancelled,
        };
        true
    }

    /// User pressed cancel: the status flips immediately; the worker's late
    /// `Cancelled` outcome is then ignored as stale.
    pub fn request_cancel(&mut self) -> bool {
        if self.is_running() {
            self.status = ExtractStatus::Cancelled;
            true
        } else {
            false
        }
    }

    pub fn fraction(&self) -> Option<f64> {
        crate::util::progress_fraction(&self.progress)
    }

    pub fn summary_text(&self) -> String {
        match &self.status {
            ExtractStatus::Running => format!("{}…", self.label),
            ExtractStatus::Done(summary) => {
                let mut text = format!(
                    "{}：完成，写入 {} 个条目（{} 字节）",
                    self.label, summary.entries_written, summary.bytes_written
                );
                if summary.entries_failed > 0 {
                    text.push_str(&format!("，失败 {} 个", summary.entries_failed));
                }
                if summary.entries_skipped > 0 {
                    text.push_str(&format!("，跳过 {} 个", summary.entries_skipped));
                }
                if !summary.warnings.is_empty() {
                    text.push_str(&format!("，警告 {} 条", summary.warnings.len()));
                }
                text
            }
            ExtractStatus::Failed(message) => format!("{}：失败 — {message}", self.label),
            ExtractStatus::Cancelled => format!("{}：已取消", self.label),
        }
    }
}

/// Convert single-entry progress into the shared [`Progress`] shape.
#[allow(dead_code)]
pub fn single_progress_to_progress(progress: &ExtractProgress) -> Progress {
    Progress {
        phase: Some(Phase::Extracting),
        entries_done: progress.entries_done,
        entries_total: progress.entries_total,
        bytes_done: progress.bytes_done,
        bytes_total: progress.bytes_total,
        current: progress.current.clone(),
    }
}

// ---------------------------------------------------------------------------
// Password retry state
// ---------------------------------------------------------------------------

/// Outcome of pressing "确定" in the password prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasswordAction {
    /// Submit the (non-empty) password.
    Submit(String),
    /// Empty password: stay open and show a hint.
    Stay,
    /// The user cancelled.
    Cancel,
}

/// State of the encrypted-archive password prompt. Wrong passwords keep the
/// dialog open, remember the failure message and let the user retry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PasswordPrompt {
    pub visible: bool,
    pub input: String,
    pub error: Option<String>,
    /// Number of passwords submitted so far (including failed ones).
    pub attempts: u32,
    /// Archive the prompt is for (shown in the dialog).
    pub archive_name: String,
}

impl PasswordPrompt {
    /// Open the prompt for a new archive.
    pub fn open(&mut self, archive_name: impl Into<String>) {
        self.visible = true;
        self.input.clear();
        self.error = None;
        self.attempts = 0;
        self.archive_name = archive_name.into();
    }

    /// Close and clear everything.
    pub fn close(&mut self) {
        self.visible = false;
        self.input.clear();
        self.error = None;
        self.attempts = 0;
        self.archive_name.clear();
    }

    /// Submit the current input.
    pub fn submit(&mut self) -> PasswordAction {
        let password = self.input.trim().to_string();
        if password.is_empty() {
            self.error = Some("请输入密码。".to_string());
            return PasswordAction::Stay;
        }
        self.attempts = self.attempts.saturating_add(1);
        self.input.clear();
        PasswordAction::Submit(password)
    }

    /// The submitted password was rejected: keep the prompt open for a retry.
    pub fn fail(&mut self, message: impl Into<String>) {
        self.visible = true;
        self.input.clear();
        self.error = Some(message.into());
    }

    /// The archive opened: the prompt is no longer needed.
    pub fn success(&mut self) {
        self.close();
    }

    pub fn cancel(&mut self) -> PasswordAction {
        self.close();
        PasswordAction::Cancel
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, is_dir: bool, size: Option<u64>) -> ArchiveEntry {
        ArchiveEntry {
            path: path.to_string(),
            is_dir,
            size,
            packed_size: size.map(|s| s / 2),
            modified: size.map(|s| s as i64),
            encrypted: false,
        }
    }

    #[test]
    fn breadcrumbs_walk_from_root_to_nested_dir() {
        assert_eq!(
            breadcrumbs(""),
            vec![("根目录".to_string(), String::new())]
        );
        assert_eq!(
            breadcrumbs("a/b"),
            vec![
                ("根目录".to_string(), String::new()),
                ("a".to_string(), "a".to_string()),
                ("b".to_string(), "a/b".to_string()),
            ]
        );
        assert_eq!(breadcrumbs("/a//b/"), breadcrumbs("a/b"));
    }

    #[test]
    fn parent_dir_stops_at_root() {
        assert_eq!(parent_dir(""), None);
        assert_eq!(parent_dir("a"), Some(String::new()));
        assert_eq!(parent_dir("a/b"), Some("a".to_string()));
        assert_eq!(parent_dir("a/b/c/"), Some("a/b".to_string()));
    }

    #[test]
    fn join_and_name_helpers() {
        assert_eq!(join_dir("", "x.txt"), "x.txt");
        assert_eq!(join_dir("a/b", "x.txt"), "a/b/x.txt");
        assert_eq!(entry_name("a/b/x.txt"), "x.txt");
        assert_eq!(entry_name("x.txt"), "x.txt");
        assert_eq!(entry_parent("a/b/x.txt"), "a/b");
        assert_eq!(entry_parent("x.txt"), "");
    }

    #[test]
    fn sort_puts_directories_first_then_key() {
        let mut entries = vec![
            entry("b.txt", false, Some(10)),
            entry("dir", true, None),
            entry("a.txt", false, Some(30)),
            entry("c.txt", false, Some(20)),
        ];
        sort_entries(&mut entries, SortKey::Name);
        let names: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(names, vec!["dir", "a.txt", "b.txt", "c.txt"]);

        sort_entries(&mut entries, SortKey::Size);
        let names: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(names, vec!["dir", "b.txt", "c.txt", "a.txt"]);

        sort_entries(&mut entries, SortKey::Packed);
        let names: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(names, vec!["dir", "b.txt", "c.txt", "a.txt"]);

        sort_entries(&mut entries, SortKey::Modified);
        let names: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(names, vec!["dir", "b.txt", "c.txt", "a.txt"]);
    }

    #[test]
    fn sort_is_case_insensitive_and_stable() {
        let mut entries = vec![
            entry("B.txt", false, Some(1)),
            entry("a.txt", false, Some(1)),
            entry("C.txt", false, Some(1)),
        ];
        sort_entries(&mut entries, SortKey::Name);
        let names: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(names, vec!["a.txt", "B.txt", "C.txt"]);
    }

    #[test]
    fn preview_kind_classifies_text_image_and_other() {
        assert_eq!(preview_kind("notes.txt"), PreviewKind::Text);
        assert_eq!(preview_kind("a/b/readme.MD"), PreviewKind::Text);
        assert_eq!(preview_kind("data.json"), PreviewKind::Text);
        assert_eq!(preview_kind("pic.png"), PreviewKind::Image);
        assert_eq!(preview_kind("photo.JPG"), PreviewKind::Image);
        assert_eq!(preview_kind("photo.jpeg"), PreviewKind::Image);
        assert_eq!(preview_kind("bin.dat"), PreviewKind::Other);
        assert_eq!(preview_kind("archive.zip"), PreviewKind::Other);
        assert_eq!(preview_kind("noext"), PreviewKind::Other);
    }

    #[test]
    fn text_preview_truncates_at_256kb() {
        let small = decode_text_preview(b"hello");
        assert_eq!(small.text, "hello");
        assert!(!small.truncated);
        assert_eq!(small.shown_bytes, 5);

        let mut big = vec![b'a'; TEXT_PREVIEW_LIMIT + 1];
        big[TEXT_PREVIEW_LIMIT] = b'b';
        let decoded = decode_text_preview(&big);
        assert!(decoded.truncated);
        assert_eq!(decoded.shown_bytes, TEXT_PREVIEW_LIMIT);
        assert_eq!(decoded.text.len(), TEXT_PREVIEW_LIMIT);
        assert!(!decoded.text.contains('b'));

        // Exactly at the limit is not truncated.
        let exact = vec![b'x'; TEXT_PREVIEW_LIMIT];
        let decoded = decode_text_preview(&exact);
        assert!(!decoded.truncated);
    }

    #[test]
    fn text_preview_drops_a_cut_multibyte_char() {
        let mut bytes = vec![b'a'; TEXT_PREVIEW_LIMIT - 1];
        // '中' is 3 bytes; only 2 fit before the limit.
        bytes.extend_from_slice("中".as_bytes());
        let decoded = decode_text_preview(&bytes);
        assert!(decoded.truncated);
        assert_eq!(decoded.shown_bytes, TEXT_PREVIEW_LIMIT);
        assert_eq!(decoded.text.len(), TEXT_PREVIEW_LIMIT - 1);
        assert!(!decoded.text.contains('\u{FFFD}'));
    }

    #[test]
    fn text_preview_replaces_invalid_utf8_lossily() {
        let decoded = decode_text_preview(b"ok\xffbad");
        assert!(decoded.text.contains('\u{FFFD}'));
        assert!(!decoded.truncated);
    }

    #[test]
    fn unix_time_formats_utc_dates() {
        assert_eq!(format_unix_time(Some(0)), "1970-01-01 00:00:00");
        assert_eq!(
            format_unix_time(Some(1_700_000_000)),
            "2023-11-14 22:13:20"
        );
        assert_eq!(format_unix_time(Some(951_782_400)), "2000-02-29 00:00:00");
        assert_eq!(format_unix_time(None), "—");
        assert_eq!(format_unix_time(Some(-5)), "—");
    }

    #[test]
    fn nav_enters_directories_and_selects_files() {
        let mut nav = BrowserNav::new();
        nav.set_entries(
            vec![
                entry("docs", true, None),
                entry("a.txt", false, Some(3)),
            ],
            SortKey::Name,
        );
        assert_eq!(nav.current_dir, "");
        assert_eq!(nav.selected_entry(), None);
        assert_eq!(nav.parent(), None);
        assert!(!nav.go_up());

        assert_eq!(nav.activate("a.txt"), Activation::SelectedFile("a.txt".into()));
        assert_eq!(nav.selected.as_deref(), Some("a.txt"));
        assert!(nav.selected_file().is_some());
        assert_eq!(nav.activate("missing"), Activation::Missing);

        assert_eq!(nav.activate("docs"), Activation::EnteredDir("docs".into()));
        assert_eq!(nav.current_dir, "docs");
        assert!(nav.entries.is_empty());
        assert_eq!(nav.selected, None);
        assert_eq!(nav.parent(), Some(String::new()));
        assert_eq!(
            nav.breadcrumbs(),
            vec![
                ("根目录".to_string(), String::new()),
                ("docs".to_string(), "docs".to_string()),
            ]
        );

        assert!(nav.go_up());
        assert_eq!(nav.current_dir, "");
        assert_eq!(nav.entries.len(), 0);
    }

    #[test]
    fn nav_select_only_accepts_listed_paths_and_resort_keeps_selection() {
        let mut nav = BrowserNav::new();
        nav.set_entries(
            vec![
                entry("big.bin", false, Some(100)),
                entry("small.bin", false, Some(1)),
                entry("dir", true, None),
            ],
            SortKey::Name,
        );
        nav.select("nope");
        assert_eq!(nav.selected, None);
        nav.select("big.bin");
        assert_eq!(nav.selected.as_deref(), Some("big.bin"));
        nav.resort(SortKey::Size);
        assert_eq!(nav.selected.as_deref(), Some("big.bin"));
        assert_eq!(nav.entries[0].path, "dir");
        assert_eq!(nav.entries[1].path, "small.bin");
        assert_eq!(nav.entries[2].path, "big.bin");
    }

    #[test]
    fn extract_paths_filters_directories() {
        let entries = vec![
            entry("dir", true, None),
            entry("a.txt", false, Some(1)),
            entry("b.txt", false, Some(2)),
        ];
        assert_eq!(extract_paths(&entries, None, true), vec!["a.txt", "b.txt"]);
        assert_eq!(extract_paths(&entries, Some("a.txt"), false), vec!["a.txt"]);
        assert!(extract_paths(&entries, Some("dir"), false).is_empty());
        assert!(extract_paths(&entries, Some("missing"), false).is_empty());
        assert!(extract_paths(&entries, None, false).is_empty());
    }

    #[test]
    fn extract_state_machine_runs_to_done() {
        let mut state = ExtractState::new("提取全部（2 项）");
        assert!(state.is_running());
        state.apply_progress(Progress {
            entries_done: 1,
            entries_total: Some(2),
            bytes_done: 5,
            bytes_total: Some(10),
            current: Some("a.txt".into()),
            ..Progress::default()
        });
        assert_eq!(state.fraction(), Some(0.5));

        let summary = ExtractSummary {
            entries_written: 2,
            entries_failed: 0,
            entries_skipped: 0,
            bytes_written: 10,
            warnings: Vec::new(),
        };
        assert!(state.apply_outcome(ExtractOutcome::Done(summary.clone())));
        assert!(!state.is_running());
        assert_eq!(state.status, ExtractStatus::Done(summary));
        assert!(state.summary_text().contains("写入 2 个条目"));

        // Late progress / outcome after completion is ignored.
        state.apply_progress(Progress::default());
        assert!(!state.apply_outcome(ExtractOutcome::Failed("late".into())));
        assert!(!state.request_cancel());
    }

    #[test]
    fn extract_state_machine_cancel_wins_over_late_outcome() {
        let mut state = ExtractState::new("提取选中：a.txt");
        assert!(state.request_cancel());
        assert_eq!(state.status, ExtractStatus::Cancelled);
        assert!(!state.request_cancel());
        assert!(!state.apply_outcome(ExtractOutcome::Cancelled));
        assert_eq!(state.status, ExtractStatus::Cancelled);
        assert!(state.summary_text().contains("已取消"));
    }

    #[test]
    fn extract_state_machine_records_failure_and_warnings() {
        let mut state = ExtractState::new("提取全部");
        assert!(state.apply_outcome(ExtractOutcome::Failed("磁盘已满".into())));
        assert_eq!(state.status, ExtractStatus::Failed("磁盘已满".into()));
        assert!(state.summary_text().contains("磁盘已满"));

        let mut state = ExtractState::new("提取全部");
        let summary = ExtractSummary {
            entries_written: 1,
            entries_failed: 1,
            entries_skipped: 1,
            bytes_written: 7,
            warnings: vec!["w".into()],
        };
        state.apply_outcome(ExtractOutcome::Done(summary));
        let text = state.summary_text();
        assert!(text.contains("失败 1 个"));
        assert!(text.contains("跳过 1 个"));
        assert!(text.contains("警告 1 条"));
    }

    #[test]
    fn single_progress_converts_to_progress() {
        let single = ExtractProgress {
            entries_total: Some(1),
            entries_done: 1,
            bytes_done: 9,
            bytes_total: Some(9),
            current: Some("a.txt".into()),
        };
        let progress = single_progress_to_progress(&single);
        assert_eq!(progress.phase, Some(Phase::Extracting));
        assert_eq!(progress.entries_done, 1);
        assert_eq!(progress.bytes_done, 9);
        assert_eq!(progress.current.as_deref(), Some("a.txt"));
    }

    #[test]
    fn password_prompt_retries_after_failure() {
        let mut prompt = PasswordPrompt::default();
        prompt.open("secret.zip");
        assert!(prompt.visible);
        assert_eq!(prompt.archive_name, "secret.zip");

        // Empty input stays open with a hint.
        prompt.input = "   ".into();
        assert_eq!(prompt.submit(), PasswordAction::Stay);
        assert!(prompt.visible);
        assert_eq!(prompt.attempts, 0);
        assert!(prompt.error.as_deref().unwrap().contains("请输入密码"));

        // A non-empty password is submitted and cleared from the field.
        prompt.input = "hunter2".into();
        assert_eq!(prompt.submit(), PasswordAction::Submit("hunter2".into()));
        assert_eq!(prompt.attempts, 1);
        assert!(prompt.input.is_empty());
        assert!(prompt.visible);

        // Wrong password: keep the dialog open, show the error, allow retry.
        prompt.fail("密码错误");
        assert!(prompt.visible);
        assert_eq!(prompt.error.as_deref(), Some("密码错误"));
        assert!(prompt.input.is_empty());
        assert_eq!(prompt.attempts, 1);
        prompt.input = "correct horse".into();
        assert_eq!(
            prompt.submit(),
            PasswordAction::Submit("correct horse".into())
        );
        assert_eq!(prompt.attempts, 2);
        assert!(prompt.error.is_some(), "error stays until the next result");

        // Success closes and clears the prompt.
        prompt.success();
        assert!(!prompt.visible);
        assert_eq!(prompt.attempts, 0);
        assert_eq!(prompt.error, None);
        assert_eq!(prompt.input, "");
    }

    #[test]
    fn password_prompt_cancel_closes() {
        let mut prompt = PasswordPrompt::default();
        prompt.open("x.zip");
        prompt.input = "abc".into();
        prompt.fail("bad");
        assert_eq!(prompt.cancel(), PasswordAction::Cancel);
        assert!(!prompt.visible);
        assert_eq!(prompt.error, None);
        assert_eq!(prompt.input, "");
        assert_eq!(prompt.attempts, 0);
    }
}
