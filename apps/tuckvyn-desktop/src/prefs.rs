//! Small user preferences file: window size, theme, locale, last folders and
//! the drag-out cache quota.
//!
//! Stored as `key=value` lines under the per-user config directory
//! (`%APPDATA%\Tuckvyn` on Windows, `$XDG_CONFIG_HOME/tuckvyn` or
//! `~/.config/tuckvyn` elsewhere). Values are escaped so arbitrary paths
//! survive a round trip, and anything unreadable falls back to defaults.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use cpui::Appearance;

use crate::dragout::{DEFAULT_QUOTA_MB, clamp_quota_mb};

pub const MIN_WINDOW_W: f32 = 860.0;
pub const MIN_WINDOW_H: f32 = 560.0;
pub const DEFAULT_WINDOW_W: f32 = 1120.0;
pub const DEFAULT_WINDOW_H: f32 = 740.0;
const MAX_WINDOW_W: f32 = 7680.0;
const MAX_WINDOW_H: f32 = 4320.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn to_appearance(self) -> Appearance {
        match self {
            ThemeMode::System => Appearance::System,
            ThemeMode::Light => Appearance::Light,
            ThemeMode::Dark => Appearance::Dark,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ThemeMode::System => "system",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "system" => Some(ThemeMode::System),
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            _ => None,
        }
    }
}

/// Language of the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocaleChoice {
    ZhCn,
    En,
}

impl LocaleChoice {
    pub fn name(self) -> &'static str {
        match self {
            LocaleChoice::ZhCn => "zh-CN",
            LocaleChoice::En => "en",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "zh-CN" | "zh" => Some(LocaleChoice::ZhCn),
            "en" | "en-US" => Some(LocaleChoice::En),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub window_w: f32,
    pub window_h: f32,
    pub maximized: bool,
    pub theme: ThemeMode,
    pub locale: LocaleChoice,
    /// Upper bound of the drag-out cache in MiB (clamped to 256 MiB – 8 GiB).
    pub drag_cache_quota_mb: u64,
    pub last_open_dir: Option<PathBuf>,
    pub last_extract_dir: Option<PathBuf>,
    pub last_create_dir: Option<PathBuf>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            window_w: DEFAULT_WINDOW_W,
            window_h: DEFAULT_WINDOW_H,
            maximized: false,
            theme: ThemeMode::System,
            locale: LocaleChoice::ZhCn,
            drag_cache_quota_mb: DEFAULT_QUOTA_MB,
            last_open_dir: None,
            last_extract_dir: None,
            last_create_dir: None,
        }
    }
}

impl Prefs {
    /// Load from the default config location; missing/corrupt files give defaults.
    pub fn load() -> Self {
        match prefs_path() {
            Some(path) => Self::load_from(&path),
            None => Self::default(),
        }
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        Self::parse(&text)
    }

    /// Parse the `key=value` format; malformed lines and values are ignored.
    pub fn parse(text: &str) -> Self {
        let mut prefs = Self::default();
        let mut map: BTreeMap<&str, &str> = BTreeMap::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                map.insert(key.trim(), value.trim());
            }
        }
        if let Some(value) = map.get("window_w").and_then(|v| v.parse::<f32>().ok())
            && value.is_finite()
            && value > 0.0
        {
            prefs.window_w = value.clamp(MIN_WINDOW_W, MAX_WINDOW_W);
        }
        if let Some(value) = map.get("window_h").and_then(|v| v.parse::<f32>().ok())
            && value.is_finite()
            && value > 0.0
        {
            prefs.window_h = value.clamp(MIN_WINDOW_H, MAX_WINDOW_H);
        }
        if let Some(value) = map.get("maximized") {
            prefs.maximized = *value == "true" || *value == "1";
        }
        if let Some(value) = map.get("theme").and_then(|v| ThemeMode::from_name(v)) {
            prefs.theme = value;
        }
        if let Some(value) = map.get("locale").and_then(|v| LocaleChoice::from_name(v)) {
            prefs.locale = value;
        }
        if let Some(value) = map
            .get("drag_cache_quota_mb")
            .and_then(|v| v.parse::<u64>().ok())
        {
            prefs.drag_cache_quota_mb = clamp_quota_mb(value);
        }
        prefs.last_open_dir = map
            .get("last_open_dir")
            .map(|v| unescape(v))
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        prefs.last_extract_dir = map
            .get("last_extract_dir")
            .map(|v| unescape(v))
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        prefs.last_create_dir = map
            .get("last_create_dir")
            .map(|v| unescape(v))
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        prefs
    }

    /// Serialize to the `key=value` format.
    pub fn serialize(&self) -> String {
        let mut out = String::new();
        out.push_str("# Tuckvyn desktop preferences\n");
        out.push_str(&format!("window_w={:.0}\n", self.window_w.max(1.0)));
        out.push_str(&format!("window_h={:.0}\n", self.window_h.max(1.0)));
        out.push_str(&format!("maximized={}\n", self.maximized));
        out.push_str(&format!("theme={}\n", self.theme.name()));
        out.push_str(&format!("locale={}\n", self.locale.name()));
        out.push_str(&format!(
            "drag_cache_quota_mb={}\n",
            clamp_quota_mb(self.drag_cache_quota_mb)
        ));
        for (key, value) in [
            ("last_open_dir", &self.last_open_dir),
            ("last_extract_dir", &self.last_extract_dir),
            ("last_create_dir", &self.last_create_dir),
        ] {
            if let Some(path) = value {
                out.push_str(&format!("{key}={}\n", escape(&path.to_string_lossy())));
            }
        }
        out
    }

    /// Best-effort save; failures are reported to the caller but never panic.
    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = prefs_path() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "无法确定配置目录",
            ));
        };
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, self.serialize())
    }

    /// Directory that should be suggested to an open dialog.
    pub fn open_dir(&self) -> PathBuf {
        self.last_open_dir.clone().unwrap_or_else(default_dir)
    }

    pub fn extract_dir(&self) -> PathBuf {
        self.last_extract_dir
            .clone()
            .or_else(|| self.last_open_dir.clone())
            .unwrap_or_else(default_dir)
    }

    pub fn create_dir(&self) -> PathBuf {
        self.last_create_dir.clone().unwrap_or_else(default_dir)
    }
}

fn default_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Per-user config file path (`%APPDATA%\Tuckvyn\desktop.ini` on Windows).
pub fn prefs_path() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|h| PathBuf::from(h).join(".config"))
            })
    }?;
    Some(base.join("Tuckvyn").join("desktop.ini"))
}

/// Escape backslashes, newlines, carriage returns and `%` for the line format.
fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '\\' => out.push_str("%5C"),
            '\n' => out.push_str("%0A"),
            '\r' => out.push_str("%0D"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        let hex: String = chars.by_ref().take(2).collect();
        let decoded = match hex.as_str() {
            "25" => Some('%'),
            "5C" => Some('\\'),
            "0A" => Some('\n'),
            "0D" => Some('\r'),
            _ => None,
        };
        match decoded {
            Some(c) => out.push(c),
            None => {
                out.push('%');
                out.push_str(&hex);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let prefs = Prefs::default();
        assert_eq!(prefs.window_w, DEFAULT_WINDOW_W);
        assert_eq!(prefs.window_h, DEFAULT_WINDOW_H);
        assert!(!prefs.maximized);
        assert_eq!(prefs.theme, ThemeMode::System);
        assert_eq!(prefs.locale, LocaleChoice::ZhCn);
        assert_eq!(prefs.drag_cache_quota_mb, DEFAULT_QUOTA_MB);
        assert!(prefs.last_open_dir.is_none());
        let text = prefs.serialize();
        let parsed = Prefs::parse(&text);
        assert_eq!(parsed, prefs);
    }

    #[test]
    fn windows_paths_round_trip() {
        let prefs = Prefs {
            window_w: 1300.0,
            window_h: 800.0,
            maximized: true,
            theme: ThemeMode::Dark,
            locale: LocaleChoice::En,
            drag_cache_quota_mb: 2048,
            last_open_dir: Some(PathBuf::from(r"D:\文档\100% 完成\a=b.zip")),
            last_extract_dir: Some(PathBuf::from(r"C:\out\line\nbreak")),
            last_create_dir: None,
        };
        let text = prefs.serialize();
        let parsed = Prefs::parse(&text);
        assert_eq!(parsed, prefs);
        assert!(text.contains(r"D:\文档\100% 完成\a=b.zip") || text.contains("D:"));
    }

    #[test]
    fn malformed_values_fall_back_to_defaults() {
        let text = "window_w=abc\nwindow_h=-5\nmaximized=maybe\ntheme=neon\nlocale=xx\nlast_open_dir=\nlast_extract_dir=%ZZ\n# comment\nnoequals\n";
        let prefs = Prefs::parse(text);
        assert_eq!(prefs.window_w, DEFAULT_WINDOW_W);
        assert_eq!(prefs.window_h, DEFAULT_WINDOW_H);
        assert!(!prefs.maximized);
        assert_eq!(prefs.theme, ThemeMode::System);
        assert_eq!(prefs.locale, LocaleChoice::ZhCn);
        assert_eq!(prefs.last_open_dir, None);
        // An unknown escape is kept literally rather than dropped.
        assert_eq!(prefs.last_extract_dir, Some(PathBuf::from("%ZZ")));
        // Non-finite window sizes are ignored too.
        let prefs = Prefs::parse("window_w=NaN\nwindow_h=inf\n");
        assert_eq!(prefs.window_w, DEFAULT_WINDOW_W);
        assert_eq!(prefs.window_h, DEFAULT_WINDOW_H);
        // A malformed quota falls back to the default; values are clamped.
        let prefs = Prefs::parse("drag_cache_quota_mb=lots\n");
        assert_eq!(prefs.drag_cache_quota_mb, DEFAULT_QUOTA_MB);
        let prefs = Prefs::parse("drag_cache_quota_mb=1\n");
        assert_eq!(prefs.drag_cache_quota_mb, 256);
        let prefs = Prefs::parse("drag_cache_quota_mb=999999\n");
        assert_eq!(prefs.drag_cache_quota_mb, 8192);
        let prefs = Prefs::parse("drag_cache_quota_mb=512\n");
        assert_eq!(prefs.drag_cache_quota_mb, 512);
    }

    #[test]
    fn tiny_and_huge_windows_are_clamped() {
        let prefs = Prefs::parse("window_w=10\nwindow_h=10\n");
        assert_eq!(prefs.window_w, MIN_WINDOW_W);
        assert_eq!(prefs.window_h, MIN_WINDOW_H);
        let prefs = Prefs::parse("window_w=999999\nwindow_h=999999\n");
        assert_eq!(prefs.window_w, MAX_WINDOW_W);
        assert_eq!(prefs.window_h, MAX_WINDOW_H);
        // Integer-looking serialized values parse back.
        let prefs = Prefs::parse(&Prefs::default().serialize());
        assert_eq!(prefs.window_w, DEFAULT_WINDOW_W);
    }

    #[test]
    fn missing_file_loads_defaults() {
        let dir = std::env::temp_dir().join(format!(
            "tuckvyn-desktop-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let file = dir.join("missing").join("desktop.ini");
        let prefs = Prefs::load_from(&file);
        assert_eq!(prefs, Prefs::default());
    }

    #[test]
    fn save_and_load_round_trip_on_disk() {
        let dir = std::env::temp_dir().join(format!(
            "tuckvyn-desktop-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let file = dir.join("nested").join("desktop.ini");
        let prefs = Prefs {
            theme: ThemeMode::Light,
            last_open_dir: Some(PathBuf::from(r"D:\压缩包")),
            ..Prefs::default()
        };
        prefs.save_to(&file).expect("save prefs");
        let loaded = Prefs::load_from(&file);
        assert_eq!(loaded, prefs);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn theme_mode_maps_to_appearance() {
        assert_eq!(ThemeMode::System.to_appearance(), Appearance::System);
        assert_eq!(ThemeMode::Light.to_appearance(), Appearance::Light);
        assert_eq!(ThemeMode::Dark.to_appearance(), Appearance::Dark);
        for mode in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
            assert_eq!(ThemeMode::from_name(mode.name()), Some(mode));
        }
        assert_eq!(ThemeMode::from_name("blue"), None);
        for locale in [LocaleChoice::ZhCn, LocaleChoice::En] {
            assert_eq!(LocaleChoice::from_name(locale.name()), Some(locale));
        }
        assert_eq!(LocaleChoice::from_name("fr"), None);
    }

    #[test]
    fn escape_handles_percent_backslash_and_newlines() {
        assert_eq!(escape("a\\b%c\nd\re"), "a%5Cb%25c%0Ad%0De");
        assert_eq!(unescape("a%5Cb%25c%0Ad%0De"), "a\\b%c\nd\re");
        assert_eq!(unescape("plain"), "plain");
        assert_eq!(unescape("bad%4"), "bad%4");
    }
}
