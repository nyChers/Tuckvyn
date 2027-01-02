//! Pure presentation helpers for the desktop shell.
//!
//! Everything in here is independent of CPUI so it can be unit tested
//! headlessly: size/label formatting, entry-table rows, progress text,
//! create-form option tables and password-input conversion.

use std::path::Path;

use tuckvyn_app::{ExtractOutcome, Phase, Progress, TestReport};
use tuckvyn_core::{
    ArchiveError, CompressionLevel, EncryptionKind, EntryId, EntryKind, EntryMeta, FormatId,
    SecretBytes, WriteSummary,
};

/// Placeholder shown for unknown metadata.
pub const NONE: &str = "—";

/// Human readable size using binary units (1 KB = 1024 B).
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// Size cell for the entry table; `None` becomes an em dash.
pub fn format_size_opt(bytes: Option<u64>) -> String {
    match bytes {
        Some(b) => format_size(b),
        None => NONE.to_string(),
    }
}

/// User-facing Chinese label for an extraction/create phase.
pub fn phase_label(phase: Phase) -> &'static str {
    match phase {
        Phase::Probing => "探测格式",
        Phase::Listing => "读取目录",
        Phase::Planning => "规划",
        Phase::Extracting => "解压",
        Phase::Reading => "读取",
        Phase::Writing => "写入",
        Phase::Verifying => "校验",
        Phase::Committing => "提交",
        Phase::Finalizing => "收尾",
    }
}

/// Progress bar fraction: bytes first, then entries, else indeterminate.
pub fn progress_fraction(progress: &Progress) -> Option<f64> {
    if let Some(total) = progress.bytes_total.filter(|t| *t > 0) {
        return Some((progress.bytes_done as f64 / total as f64).clamp(0.0, 1.0));
    }
    if let Some(total) = progress.entries_total.filter(|t| *t > 0) {
        return Some((progress.entries_done as f64 / total as f64).clamp(0.0, 1.0));
    }
    None
}

/// One-line progress description, e.g. `解压 · 条目 3/10 · 1.0 KB / 4.0 KB · 当前：a.txt`.
pub fn progress_text(progress: &Progress) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(phase) = progress.phase {
        parts.push(phase_label(phase).to_string());
    }
    if let Some(total) = progress.entries_total {
        if total > 0 || progress.entries_done > 0 {
            parts.push(format!(
                "条目 {}/{}",
                progress.entries_done.min(total),
                total
            ));
        }
    } else if progress.entries_done > 0 {
        parts.push(format!("已处理 {} 个条目", progress.entries_done));
    }
    if let Some(total) = progress.bytes_total {
        if total > 0 {
            parts.push(format!(
                "{} / {}",
                format_size(progress.bytes_done.min(total)),
                format_size(total)
            ));
        }
    } else if progress.bytes_done > 0 {
        parts.push(format!("已处理 {}", format_size(progress.bytes_done)));
    }
    if let Some(current) = progress.current.as_deref().filter(|s| !s.is_empty()) {
        parts.push(format!("当前：{current}"));
    }
    parts.join(" · ")
}

/// Compression method cell. Archives often omit it for stored/dir entries.
pub fn method_label(method: Option<&str>) -> String {
    match method.map(str::trim) {
        Some(m) if !m.is_empty() => m.to_string(),
        _ => NONE.to_string(),
    }
}

/// Encryption cell: `AES-256`, `ZipCrypto`, … or an em dash when none.
pub fn encryption_label(kind: Option<EncryptionKind>) -> String {
    match kind {
        Some(k) => k.name().to_string(),
        None => NONE.to_string(),
    }
}

/// Display path for labels and result cards.
pub fn display_path(path: &Path) -> String {
    path.display().to_string()
}

/// File name of a path, falling back to the whole path.
pub fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| display_path(path))
}

/// One row of the archive entry table, already formatted for rendering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryRow {
    pub name: String,
    pub size: String,
    pub compressed: String,
    pub method: String,
    pub encrypted: String,
}

impl EntryRow {
    pub fn from_meta(meta: &EntryMeta) -> Self {
        Self {
            name: meta.path.display.clone(),
            size: format_size_opt(meta.size),
            compressed: format_size_opt(meta.compressed_size),
            method: method_label(meta.method.as_deref()),
            encrypted: encryption_label(meta.encrypted),
        }
    }

    /// Short description used for the selected-entry strip.
    pub fn detail(&self) -> String {
        format!(
            "已选：{} · 大小 {} · 压缩后 {} · 方法 {} · 加密 {}",
            self.name, self.size, self.compressed, self.method, self.encrypted
        )
    }
}

/// Everything the main window needs to know about the opened archive.
#[derive(Clone, Debug)]
pub struct ArchiveView {
    pub path: std::path::PathBuf,
    pub file_name: String,
    pub rows: Vec<EntryRow>,
    /// Entry ids in the same order as `rows`, for extracting a selection.
    pub ids: Vec<EntryId>,
    pub entry_count: usize,
    pub file_count: usize,
    pub dir_count: usize,
    /// Sum of known uncompressed sizes, or `None` if no entry reported one.
    pub total_size: Option<u64>,
    /// Sum of known compressed sizes, or `None` if no entry reported one.
    pub total_compressed: Option<u64>,
    pub encrypted_count: usize,
}

impl ArchiveView {
    pub fn from_entries(path: std::path::PathBuf, entries: &[EntryMeta]) -> Self {
        let mut file_count = 0usize;
        let mut dir_count = 0usize;
        let mut encrypted_count = 0usize;
        let mut known_size = 0u64;
        let mut known_compressed = 0u64;
        let mut has_size = false;
        let mut has_compressed = false;
        let rows: Vec<EntryRow> = entries
            .iter()
            .map(|meta| {
                match meta.kind {
                    EntryKind::File => file_count += 1,
                    EntryKind::Dir => dir_count += 1,
                    _ => {}
                }
                if meta.encrypted.is_some() {
                    encrypted_count += 1;
                }
                if let Some(size) = meta.size {
                    known_size = known_size.saturating_add(size);
                    has_size = true;
                }
                if let Some(size) = meta.compressed_size {
                    known_compressed = known_compressed.saturating_add(size);
                    has_compressed = true;
                }
                EntryRow::from_meta(meta)
            })
            .collect();
        let ids: Vec<EntryId> = entries.iter().map(|meta| meta.id).collect();
        let file_name = file_name_of(&path);
        Self {
            path,
            file_name,
            rows,
            ids,
            entry_count: entries.len(),
            file_count,
            dir_count,
            total_size: has_size.then_some(known_size),
            total_compressed: has_compressed.then_some(known_compressed),
            encrypted_count,
        }
    }

    /// Summary line under the archive header.
    pub fn summary(&self) -> String {
        let mut parts = vec![format!(
            "条目 {}（文件 {}，目录 {}）",
            self.entry_count, self.file_count, self.dir_count
        )];
        parts.push(format!("原始大小 {}", format_size_opt(self.total_size)));
        parts.push(format!("压缩后 {}", format_size_opt(self.total_compressed)));
        if self.encrypted_count > 0 {
            parts.push(format!("加密条目 {}", self.encrypted_count));
        }
        parts.join(" · ")
    }
}

/// Does the file name look like something an archive reader should try?
pub fn looks_like_archive(path: &Path) -> bool {
    const SUFFIXES: [&str; 16] = [
        ".zip", ".zipx", ".7z", ".rar", ".tar", ".gz", ".tgz", ".bz2", ".tbz", ".tbz2", ".xz",
        ".txz", ".zst", ".zstd", ".tzst", ".lz4",
    ];
    let Some(name) = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
    else {
        return false;
    };
    SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
}

/// Short label for a format in selects and badges.
pub fn format_label(format: FormatId) -> &'static str {
    match format {
        FormatId::Zip => "ZIP",
        FormatId::SevenZ => "7Z",
        FormatId::Tar => "TAR",
        FormatId::Gz => "GZ（单文件）",
        FormatId::Bz2 => "BZ2（单文件）",
        FormatId::Xz => "XZ（单文件）",
        FormatId::Zstd => "ZST（单文件）",
        FormatId::Rar => "RAR",
        FormatId::TarGz => "TAR.GZ",
        FormatId::TarBz2 => "TAR.BZ2",
        FormatId::TarXz => "TAR.XZ",
        FormatId::TarZst => "TAR.ZST",
        FormatId::Lz4 => "LZ4（单文件）",
    }
}

/// Compression-level options offered by the create dialog.
pub const LEVEL_OPTIONS: &[(CompressionLevel, &str)] = &[
    (CompressionLevel::Store, "仅存储（不压缩）"),
    (CompressionLevel::Fastest, "最快"),
    (CompressionLevel::Fast, "快速"),
    (CompressionLevel::Normal, "标准"),
    (CompressionLevel::Good, "较好"),
    (CompressionLevel::Best, "最佳"),
];

/// Default file name offered by the save dialog for a new archive.
pub fn suggested_file_name(format: FormatId) -> String {
    let ext = format.extensions().first().copied().unwrap_or("zip");
    format!("archive.{ext}")
}

/// Extensions used by the save dialog filter for a new archive.
pub fn save_filter_extensions(format: FormatId) -> &'static [&'static str] {
    format.extensions()
}

/// Extensions accepted by the open-archive dialog filter.
pub const OPEN_ARCHIVE_EXTENSIONS: &[&str] = &[
    "zip", "zipx", "7z", "tar", "gz", "tgz", "bz2", "tbz", "tbz2", "xz", "txz", "zst", "zstd",
    "tzst", "lz4", "rar",
];

/// Convert the masked password field into a request secret.
///
/// An empty field means "no password"; whitespace is significant and kept.
/// The returned [`SecretBytes`] zeroizes its buffer on drop and never
/// exposes the password through `Debug`.
pub fn secret_from_input(input: &str) -> Option<SecretBytes> {
    if input.is_empty() {
        None
    } else {
        Some(SecretBytes::from_password(input))
    }
}

/// Chinese label for a codec mode name (`HighPerformance` / `PureRust`).
pub fn codec_mode_label(name: &str) -> &'static str {
    match name {
        "HighPerformance" | "high-performance" | "hp" => "高性能（原生后端）",
        "PureRust" | "pure-rust" | "rust" => "纯 Rust 后端",
        _ => "未知模式",
    }
}

/// Capability flag text used in the about dialog.
pub fn flag_label(enabled: bool) -> &'static str {
    if enabled { "支持" } else { "不支持" }
}

/// Chinese hint for an archive error; the raw error and stable code are
/// appended by [`describe_error`] so bug reports keep the technical detail.
pub fn error_hint(error: &ArchiveError) -> &'static str {
    match error {
        ArchiveError::Io(_) => "读写文件失败。",
        ArchiveError::UnsupportedFormat => "不支持的压缩包格式或文件已损坏。",
        ArchiveError::CorruptArchive { .. } => "压缩包已损坏或格式不正确。",
        ArchiveError::PasswordRequired => "该压缩包已加密，需要输入密码。",
        ArchiveError::WrongPassword => "密码不正确，请重新输入。",
        ArchiveError::Security(_) => "检测到不安全的压缩包内容（如路径穿越等），已拒绝处理。",
        ArchiveError::LimitExceeded(_) => "超出安全限制（如条目数或解压大小上限）。",
        ArchiveError::Cancelled => "操作已取消。",
        ArchiveError::Conflict(_) => "目标文件已存在；可勾选覆盖选项或更换目标后重试。",
        ArchiveError::PermissionDenied(_) => "没有权限访问目标位置。",
        ArchiveError::UnsupportedFeature(_) => "当前格式或版本不支持该功能。",
        ArchiveError::Internal(_) => "内部错误。",
    }
}

/// Error text shown to the user: Chinese hint plus the technical error and
/// its stable error code.
pub fn describe_error(error: &ArchiveError) -> String {
    format!(
        "{}（{} · {}）",
        error_hint(error),
        error,
        error.code().as_str()
    )
}

/// Whether the error means the password was missing or wrong (the caller
/// should ask for a password again).
pub fn is_password_error(error: &ArchiveError) -> bool {
    matches!(
        error,
        ArchiveError::PasswordRequired | ArchiveError::WrongPassword
    )
}

/// Elapsed time text for result lines.
pub fn format_elapsed(elapsed_ms: u64) -> String {
    if elapsed_ms < 1000 {
        format!("{elapsed_ms} 毫秒")
    } else {
        format!("{:.1} 秒", elapsed_ms as f64 / 1000.0)
    }
}

/// Default extraction folder: a sibling/nested folder named after the archive
/// stem, without the `.tar` of a `.tar.gz` double extension.
pub fn default_extract_dest(archive: &Path, base_dir: &Path) -> std::path::PathBuf {
    let stem = archive
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "extracted".to_string());
    let stem = stem.strip_suffix(".tar").unwrap_or(&stem).to_string();
    base_dir.join(stem)
}

/// Result line shown after pressing "新建压缩包" completes.
pub fn create_result_text(summary: &WriteSummary, destination: &Path, elapsed_ms: u64) -> String {
    let mut lines = vec![format!(
        "已创建 {}：{} 个条目，原始 {}，压缩后 {}，耗时 {}",
        file_name_of(destination),
        summary.entries,
        format_size(summary.bytes_in),
        format_size(summary.bytes_out),
        format_elapsed(elapsed_ms)
    )];
    if summary.bytes_in > 0 {
        lines.push(format!(
            "压缩率：{:.1}%",
            summary.bytes_out as f64 / summary.bytes_in as f64 * 100.0
        ));
    }
    append_warnings(&mut lines, &summary.warnings);
    lines.join("\n")
}

/// Result text shown after "解压" completes.
pub fn extract_result_text(
    outcome: &ExtractOutcome,
    destination: &Path,
    elapsed_ms: u64,
) -> String {
    let mut lines = vec![format!(
        "已解压到 {}：写入 {} 个条目，共 {}，耗时 {}",
        display_path(destination),
        outcome.entries_written,
        format_size(outcome.bytes_written),
        format_elapsed(elapsed_ms)
    )];
    if outcome.entries_failed > 0 {
        lines.push(format!("未能写入的条目：{}", outcome.entries_failed));
    }
    if outcome.entries_skipped > 0 {
        lines.push(format!("因安全策略跳过的条目：{}", outcome.entries_skipped));
    }
    append_warnings(&mut lines, &outcome.warnings);
    lines.join("\n")
}

/// Result text shown after "测试" completes.
pub fn test_result_text(report: &TestReport, elapsed_ms: u64) -> String {
    let verdict = if report.ok { "通过" } else { "失败" };
    let mut lines = vec![format!(
        "测试{}：校验 {} 个条目，共 {} 字节，耗时 {}",
        verdict,
        report.entries_tested,
        report.bytes_verified,
        format_elapsed(elapsed_ms)
    )];
    if !report.failures.is_empty() {
        lines.push(format!("失败条目（{} 项）：", report.failures.len()));
        const MAX_LINES: usize = 6;
        for failure in report.failures.iter().take(MAX_LINES) {
            lines.push(format!(
                "· {}：[{}] {}",
                failure.name, failure.code, failure.message
            ));
        }
        if report.failures.len() > MAX_LINES {
            lines.push(format!(
                "… 另有 {} 项失败",
                report.failures.len() - MAX_LINES
            ));
        }
    }
    append_warnings(&mut lines, &report.warnings);
    lines.join("\n")
}

fn append_warnings(lines: &mut Vec<String>, warnings: &[String]) {
    const MAX_LINES: usize = 4;
    if warnings.is_empty() {
        return;
    }
    lines.push(format!("提示（{} 条）：", warnings.len()));
    for warning in warnings.iter().take(MAX_LINES) {
        lines.push(format!("· {warning}"));
    }
    if warnings.len() > MAX_LINES {
        lines.push(format!("… 另有 {} 条提示", warnings.len() - MAX_LINES));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tuckvyn_core::{ArchPath, EntryId};

    fn meta(name: &str, kind: EntryKind, size: Option<u64>) -> EntryMeta {
        let mut entry = EntryMeta::new(EntryId(1), ArchPath::from_utf8(name), kind);
        entry.size = size;
        entry.compressed_size = size.map(|s| s / 2);
        entry.method = Some("Deflate".into());
        entry.encrypted = None;
        entry
    }

    #[test]
    fn sizes_use_binary_units() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1023), "1023 B");
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(1024 * 1024), "1.0 MB");
        assert_eq!(format_size(3 * 1024 * 1024 * 1024), "3.0 GB");
        assert_eq!(format_size_opt(None), NONE);
        assert_eq!(format_size_opt(Some(2048)), "2.0 KB");
    }

    #[test]
    fn entry_rows_and_archive_totals() {
        let mut encrypted = meta("secret.txt", EntryKind::File, Some(100));
        encrypted.encrypted = Some(EncryptionKind::Aes256);
        let dir = meta("docs/", EntryKind::Dir, Some(0));
        let mut unknown = meta("notes.bin", EntryKind::File, None);
        unknown.method = None;
        unknown.compressed_size = None;
        let entries = vec![encrypted, dir, unknown];

        let view = ArchiveView::from_entries(Path::new("C:/tmp/demo.zip").to_path_buf(), &entries);
        assert_eq!(view.file_name, "demo.zip");
        assert_eq!(view.entry_count, 3);
        assert_eq!(view.file_count, 2);
        assert_eq!(view.dir_count, 1);
        assert_eq!(view.encrypted_count, 1);
        assert_eq!(view.total_size, Some(100));
        assert_eq!(view.total_compressed, Some(50));
        assert_eq!(view.rows[0].encrypted, "AES-256");
        assert_eq!(view.rows[0].method, "Deflate");
        assert_eq!(view.rows[2].size, NONE);
        assert_eq!(view.rows[2].method, NONE);
        assert_eq!(view.rows[2].compressed, NONE);
        assert!(view.summary().contains("加密条目 1"));
        assert!(view.rows[0].detail().contains("AES-256"));
    }

    #[test]
    fn archive_without_sizes_has_no_totals() {
        let entry = meta("a.txt", EntryKind::File, None);
        let view = ArchiveView::from_entries(Path::new("a.tar").to_path_buf(), &[entry]);
        assert_eq!(view.total_size, None);
        assert_eq!(view.total_compressed, None);
        assert!(view.summary().contains("原始大小 —"));
    }

    #[test]
    fn labels_for_optional_metadata() {
        assert_eq!(method_label(None), NONE);
        assert_eq!(method_label(Some("  ")), NONE);
        assert_eq!(method_label(Some(" Store ")), "Store");
        assert_eq!(encryption_label(None), NONE);
        assert_eq!(
            encryption_label(Some(EncryptionKind::ZipCrypto)),
            "ZipCrypto"
        );
        assert_eq!(encryption_label(Some(EncryptionKind::Aes256)), "AES-256");
    }

    #[test]
    fn progress_fraction_prefers_bytes_then_entries() {
        let mut p = Progress::default();
        assert_eq!(progress_fraction(&p), None);
        p.entries_total = Some(4);
        p.entries_done = 2;
        assert_eq!(progress_fraction(&p), Some(0.5));
        p.bytes_total = Some(1000);
        p.bytes_done = 250;
        assert_eq!(progress_fraction(&p), Some(0.25));
        // Out-of-range values are clamped for the progress bar.
        p.bytes_done = 5000;
        assert_eq!(progress_fraction(&p), Some(1.0));
        // Zero totals fall back to entries.
        p.bytes_total = Some(0);
        assert_eq!(progress_fraction(&p), Some(0.5));
        p.entries_total = Some(0);
        assert_eq!(progress_fraction(&p), None);
    }

    #[test]
    fn progress_text_lists_phase_entries_bytes_and_current() {
        let mut p = Progress::default();
        assert_eq!(progress_text(&p), "");
        p.phase = Some(Phase::Extracting);
        p.entries_total = Some(10);
        p.entries_done = 3;
        p.bytes_total = Some(4096);
        p.bytes_done = 1024;
        p.current = Some("a.txt".into());
        let text = progress_text(&p);
        assert!(text.contains("解压"));
        assert!(text.contains("条目 3/10"));
        assert!(text.contains("1.0 KB / 4.0 KB"));
        assert!(text.contains("当前：a.txt"));

        let unknown = Progress {
            entries_done: 2,
            bytes_done: 10,
            ..Progress::default()
        };
        let text = progress_text(&unknown);
        assert!(text.contains("已处理 2 个条目"));
        assert!(text.contains("已处理 10 B"));
        assert_eq!(phase_label(Phase::Committing), "提交");
    }

    #[test]
    fn archive_detection_by_extension() {
        for name in [
            "a.zip", "a.ZIP", "a.tar.gz", "a.tgz", "a.7z", "a.tar", "a.tbz2", "a.tzst", "a.rar",
            "a.lz4", "a.LZ4",
        ] {
            assert!(looks_like_archive(Path::new(name)), "{name}");
        }
        for name in ["a.txt", "a.png", "noextension", "a.zip.bak", "archive"] {
            assert!(!looks_like_archive(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn format_helpers() {
        assert_eq!(format_label(FormatId::Zip), "ZIP");
        assert_eq!(format_label(FormatId::TarGz), "TAR.GZ");
        assert_eq!(format_label(FormatId::Lz4), "LZ4（单文件）");
        assert_eq!(suggested_file_name(FormatId::Zip), "archive.zip");
        assert_eq!(suggested_file_name(FormatId::TarGz), "archive.tar.gz");
        assert_eq!(suggested_file_name(FormatId::SevenZ), "archive.7z");
        assert_eq!(save_filter_extensions(FormatId::TarGz), &["tar.gz", "tgz"]);
        assert!(OPEN_ARCHIVE_EXTENSIONS.contains(&"zip"));
        assert!(OPEN_ARCHIVE_EXTENSIONS.contains(&"lz4"));
        assert!(
            LEVEL_OPTIONS
                .iter()
                .any(|(l, _)| *l == CompressionLevel::Normal)
        );
        assert_eq!(codec_mode_label("PureRust"), "纯 Rust 后端");
        assert_eq!(codec_mode_label("HighPerformance"), "高性能（原生后端）");
        assert_eq!(codec_mode_label("?"), "未知模式");
        assert_eq!(flag_label(true), "支持");
        assert_eq!(flag_label(false), "不支持");
    }

    #[test]
    fn password_conversion_is_redacted_in_debug() {
        assert!(secret_from_input("").is_none());
        let secret = secret_from_input("  pass word  ").expect("non-empty password");
        assert!(!secret.is_empty());
        // Whitespace is part of a password and must be preserved, not trimmed.
        assert_eq!(secret.expose(), b"  pass word  ");
        let debug = format!("{secret:?}");
        assert!(!debug.contains("pass"), "Debug leaked password: {debug}");
        assert!(debug.contains("redacted"), "unexpected Debug: {debug}");
    }
}
