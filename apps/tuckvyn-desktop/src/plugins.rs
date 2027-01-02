//! Pure display helpers for the plugin page: labels for kind / capabilities /
//! source / ABI / enabled state, deterministic ordering, and local list
//! updates after a successful enable/disable call.

use std::sync::mpsc::Sender;
use std::thread;

use crate::api::PluginInfo;
use crate::worker::Notify;

/// Human-readable plugin kind.
pub fn kind_label(kind: &str) -> String {
    match kind {
        "archive" => "归档格式".to_string(),
        "codec" => "编解码器".to_string(),
        "action" => "动作".to_string(),
        other => other.to_string(),
    }
}

/// Human-readable capability list (`read,list,extract` → `读取、列出、解压`).
pub fn capabilities_text(capabilities: &str) -> String {
    let trimmed = capabilities.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return "—".to_string();
    }
    trimmed
        .split(',')
        .map(|cap| match cap.trim() {
            "read" => "读取".to_string(),
            "list" => "列出".to_string(),
            "extract" => "解压".to_string(),
            "write" => "写入".to_string(),
            other => other.to_string(),
        })
        .filter(|cap| !cap.is_empty())
        .collect::<Vec<_>>()
        .join("、")
}

/// Human-readable plugin source.
pub fn source_label(source: &str) -> String {
    if source == "builtin" {
        "内置".to_string()
    } else if let Some(dir) = source.strip_prefix("user:") {
        format!("用户：{dir}")
    } else if let Some(dir) = source.strip_prefix("bundled:") {
        format!("随附：{dir}")
    } else {
        source.to_string()
    }
}

/// ABI compatibility text.
#[allow(dead_code)]
pub fn abi_label(abi_ok: bool) -> &'static str {
    if abi_ok {
        "兼容"
    } else {
        "不兼容"
    }
}

/// Enabled-state text (used for tooltips / detail line).
#[allow(dead_code)]
pub fn enabled_label(enabled: bool) -> &'static str {
    if enabled {
        "已启用"
    } else {
        "已停用"
    }
}

/// Sort plugins for display: built-ins first, then by name, then by id.
pub fn sort_plugins(list: &mut [PluginInfo]) {
    list.sort_by(|a, b| {
        let a_builtin = a.source == "builtin";
        let b_builtin = b.source == "builtin";
        b_builtin
            .cmp(&a_builtin)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
}

/// Update one plugin's enabled flag in the local list after the backend
/// accepted the change. Returns `false` when the id is no longer listed.
pub fn apply_toggle(list: &mut [PluginInfo], id: &str, enabled: bool) -> bool {
    match list.iter_mut().find(|plugin| plugin.id == id) {
        Some(plugin) => {
            plugin.enabled = enabled;
            true
        }
        None => false,
    }
}

/// Format a plugin error for the page's error bar.
pub fn error_text(error: &crate::api::PluginError) -> String {
    format!("{}（{}）", error, error.code())
}

// ---------------------------------------------------------------------------
// Background calls (std::thread + mpsc, woken through the cpui waker)
// ---------------------------------------------------------------------------

/// Result of a background plugin operation.
pub enum PluginEvent {
    Listed {
        refresh_id: u64,
        result: Result<Vec<PluginInfo>, String>,
    },
    Toggled {
        id: String,
        enabled: bool,
        result: Result<(), String>,
    },
}

/// Load the plugin list on a worker thread.
pub fn spawn_plugins_list(refresh_id: u64, tx: Sender<PluginEvent>, notify: Notify) {
    let _ = thread::Builder::new()
        .name("tuckvyn-plugins-list".to_string())
        .spawn(move || {
            let result = crate::api::plugins().map_err(|error| error_text(&error));
            let _ = tx.send(PluginEvent::Listed { refresh_id, result });
            notify();
        });
}

/// Enable or disable one plugin on a worker thread.
pub fn spawn_plugin_toggle(id: String, enabled: bool, tx: Sender<PluginEvent>, notify: Notify) {
    let _ = thread::Builder::new()
        .name("tuckvyn-plugins-toggle".to_string())
        .spawn(move || {
            let result = crate::api::set_plugin_enabled(&id, enabled)
                .map_err(|error| error_text(&error));
            let _ = tx.send(PluginEvent::Toggled {
                id,
                enabled,
                result,
            });
            notify();
        });
}
/// Build a [`PluginInfo`] for tests and fixtures.
#[cfg(test)]
pub fn fixture(id: &str, name: &str, source: &str, enabled: bool) -> PluginInfo {
    PluginInfo {
        id: id.to_string(),
        name: name.to_string(),
        version: "1.0.0".to_string(),
        kind: "archive".to_string(),
        capabilities: "read,list,extract".to_string(),
        enabled,
        source: source.to_string(),
        abi_ok: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_cover_known_and_unknown_values() {
        assert_eq!(kind_label("archive"), "归档格式");
        assert_eq!(kind_label("codec"), "编解码器");
        assert_eq!(kind_label("action"), "动作");
        assert_eq!(kind_label("other"), "other");

        assert_eq!(capabilities_text("read,list,extract"), "读取、列出、解压");
        assert_eq!(capabilities_text("read, write"), "读取、写入");
        assert_eq!(capabilities_text("none"), "—");
        assert_eq!(capabilities_text(""), "—");
        assert_eq!(capabilities_text("read,custom"), "读取、custom");

        assert_eq!(source_label("builtin"), "内置");
        assert_eq!(source_label("user:C:/plugins/x"), "用户：C:/plugins/x");
        assert_eq!(source_label("bundled:C:/app/plugins"), "随附：C:/app/plugins");
        assert_eq!(source_label("elsewhere"), "elsewhere");

        assert_eq!(abi_label(true), "兼容");
        assert_eq!(abi_label(false), "不兼容");
        assert_eq!(enabled_label(true), "已启用");
        assert_eq!(enabled_label(false), "已停用");
    }

    #[test]
    fn sort_puts_builtins_first_then_name() {
        let mut list = vec![
            fixture("user.z", "Zeta", "user:C:/p", false),
            fixture("builtin.tar", "TAR", "builtin", true),
            fixture("builtin.zip", "ZIP", "builtin", true),
            fixture("user.a", "alpha", "user:C:/p", true),
        ];
        sort_plugins(&mut list);
        let ids: Vec<&str> = list.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["builtin.tar", "builtin.zip", "user.a", "user.z"]);
    }

    #[test]
    fn apply_toggle_updates_only_the_named_plugin() {
        let mut list = vec![
            fixture("a", "A", "user:C:/p", true),
            fixture("b", "B", "user:C:/p", true),
        ];
        assert!(apply_toggle(&mut list, "a", false));
        assert!(!list[0].enabled);
        assert!(list[1].enabled);
        assert!(!apply_toggle(&mut list, "missing", true));
        assert!(!list[0].enabled);
    }
}
