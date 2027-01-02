//! Plugin management page: lists `tuckvyn_app::plugins()` with name, version,
//! kind, capabilities, source, ABI compatibility and an enable switch backed by
//! `tuckvyn_app::set_plugin_enabled()`, plus manual refresh and a note that
//! external plugins are separate processes.
//!
//! Backend calls run on `std::thread` workers and report through an `mpsc`
//! channel (see `plugins.rs`); the UI only reads state and records actions.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use cpui::{Align, IconName, Style, TableColumn, Ui, Waker};

use crate::api::PluginInfo;
use crate::plugins::{self, PluginEvent};

/// UI actions collected while rendering and applied after the frame.
enum Action {
    Refresh,
    Toggle { id: String, enabled: bool },
    DismissError,
}

/// State of the plugin page.
pub struct PluginsPage {
    rx: Option<Receiver<PluginEvent>>,
    plugins: Option<Vec<PluginInfo>>,
    refresh_id: u64,
    loading: bool,
    toggling: Option<String>,
    loaded_once: bool,
    error: Option<String>,
    status: String,
    waker: Option<Waker>,
}

impl PluginsPage {
    pub fn new() -> Self {
        Self {
            rx: None,
            plugins: None,
            refresh_id: 0,
            loading: false,
            toggling: None,
            loaded_once: false,
            error: None,
            status: "点击“刷新”重新读取插件列表。".to_string(),
            waker: None,
        }
    }

    fn notify(&self) -> crate::worker::Notify {
        match &self.waker {
            Some(waker) => {
                let waker = waker.clone();
                Arc::new(move || waker.wake())
            }
            None => Arc::new(|| {}),
        }
    }

    /// Start loading the plugin list on a worker thread.
    pub fn refresh(&mut self) {
        self.start_refresh(true);
    }

    /// True while the plugin list or a toggle request is in flight.
    #[cfg(test)]
    pub(crate) fn is_loading(&self) -> bool {
        self.loading || self.toggling.is_some()
    }

    /// The last successfully loaded plugin list, if any.
    #[cfg(test)]
    pub(crate) fn listed(&self) -> Option<&[PluginInfo]> {
        self.plugins.as_deref()
    }

    fn start_refresh(&mut self, announce: bool) {
        if self.toggling.is_some() {
            return;
        }
        self.refresh_id = self.refresh_id.wrapping_add(1).max(1);
        self.loading = true;
        self.error = None;
        if announce {
            self.status = "正在加载插件列表…".to_string();
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        plugins::spawn_plugins_list(self.refresh_id, tx, self.notify());
    }

    fn request_toggle(&mut self, id: String, enabled: bool) {
        if self.loading || self.toggling.is_some() {
            return;
        }
        self.toggling = Some(id.clone());
        self.error = None;
        self.status = format!("正在{}插件 {id}…", if enabled { "启用" } else { "停用" });
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        plugins::spawn_plugin_toggle(id, enabled, tx, self.notify());
    }

    /// Drain the worker channel; safe to call from `update()` and `ui()`.
    pub fn drain(&mut self) {
        let event = self.rx.as_ref().and_then(|rx| rx.try_recv().ok());
        let Some(event) = event else {
            return;
        };
        match event {
            PluginEvent::Listed { refresh_id, result } => {
                self.rx = None;
                if refresh_id != self.refresh_id {
                    return;
                }
                self.loading = false;
                match result {
                    Ok(mut list) => {
                        plugins::sort_plugins(&mut list);
                        let count = list.len();
                        self.plugins = Some(list);
                        self.error = None;
                        self.loaded_once = true;
                        if self.status.starts_with("正在加载") || self.status.is_empty() {
                            self.status = format!("共 {count} 个插件。");
                        }
                    }
                    Err(message) => {
                        self.error = Some(format!("读取插件列表失败：{message}"));
                        self.status = "读取插件列表失败。".to_string();
                    }
                }
            }
            PluginEvent::Toggled {
                id,
                enabled,
                result,
            } => {
                self.rx = None;
                self.toggling = None;
                let verb = if enabled { "启用" } else { "停用" };
                match result {
                    Ok(()) => {
                        let mut updated = false;
                        if let Some(list) = self.plugins.as_mut() {
                            updated = plugins::apply_toggle(list, &id, enabled);
                        }
                        if updated {
                            let name = self
                                .plugins
                                .as_ref()
                                .and_then(|list| list.iter().find(|plugin| plugin.id == id))
                                .map(|plugin| plugin.name.clone())
                                .unwrap_or_else(|| id.clone());
                            self.error = None;
                            self.status = format!("已{verb}插件 {name}。");
                            // Reload so backend-side effects (dependencies,
                            // refusal to disable) are reflected.
                            self.start_refresh(false);
                        } else {
                            self.error = Some(format!("插件 {id} 不在当前列表中，已刷新列表。"));
                            self.start_refresh(false);
                        }
                    }
                    Err(message) => {
                        self.error = Some(format!("{verb}插件失败：{message}"));
                        self.status = "插件状态未改变。".to_string();
                    }
                }
            }
        }
    }

    fn apply_action(&mut self, action: Action) {
        match action {
            Action::Refresh => self.refresh(),
            Action::Toggle { id, enabled } => self.request_toggle(id, enabled),
            Action::DismissError => self.error = None,
        }
    }

    /// Render the plugin page inside the main column.
    pub fn ui(&mut self, ui: &mut Ui<'_>) {
        self.waker = Some(ui.waker());
        self.drain();
        if !self.loaded_once && !self.loading && self.plugins.is_none() {
            self.start_refresh(true);
        }
        let mut actions: Vec<Action> = Vec::new();
        let busy = self.loading || self.toggling.is_some();
        let theme = ui.theme();
        ui.container(Style::column().w_fill().h_fill().gap(10.0))
            .children(|ui| {
                // Toolbar row: context hint on the left, refresh on the right.
            ui.container(Style::row().w_fill().gap(8.0).items_center())
                .children(|ui| {
                    ui.icon(IconName::Info)
                        .size(14.0)
                        .text_color(theme.muted_foreground);
                    ui.text("外部插件是独立进程：启用、停用、崩溃或退出都不会影响主程序；内置插件随主程序运行。")
                        .text_sm()
                        .muted();
                    ui.spacer();
                    if self.loading {
                        ui.spinner();
                    }
                    if ui
                        .button("刷新")
                        .outline()
                        .disabled(busy)
                        .clicked()
                    {
                        actions.push(Action::Refresh);
                    }
                });

            if let Some(error) = self.error.clone() {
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

            if self.loading && self.plugins.is_none() {
                ui.container(
                    Style::column()
                        .w_fill()
                        .h_fill()
                        .gap(8.0)
                        .items_center()
                        .justify_center(),
                )
                    .children(|ui| {
                        ui.spinner();
                        ui.text("正在加载插件列表…").text_sm().muted();
                    });
            } else if let Some(list) = self.plugins.as_ref() {
                if list.is_empty() {
                    ui.container(
                        Style::column()
                            .w_fill()
                            .h_fill()
                            .gap(8.0)
                            .items_center()
                            .justify_center(),
                    )
                    .children(|ui| {
                        ui.empty("没有插件")
                            .icon(IconName::Plug)
                            .description("未发现内置或外部插件。");
                    });
                } else {
                    let columns = [
                        TableColumn::new("名称").w_fill(),
                        TableColumn::new("版本").w(96),
                        TableColumn::new("类型").w(96),
                        TableColumn::new("能力").w(184),
                        TableColumn::new("来源").w_fill(),
                        TableColumn::new("ABI 兼容").w(88).align(Align::Center),
                        TableColumn::new("启用").w(96).align(Align::Center),
                    ];
                    ui.table(&columns, list.len())
                        .h_fill()
                        .row_height(36.0)
                        .show(|row, index| {
                            let Some(plugin) = list.get(index) else {
                                return;
                            };
                            row.text(&plugin.name).truncate();
                            row.text(&plugin.version);
                            row.text(plugins::kind_label(&plugin.kind));
                            row.text(plugins::capabilities_text(&plugin.capabilities))
                                .truncate();
                            row.text(plugins::source_label(&plugin.source)).truncate();
                            row.cell(|ui| {
                                if plugin.abi_ok {
                                    ui.badge("兼容").success();
                                } else {
                                    ui.badge("不兼容").danger();
                                }
                            });
                            row.cell(|ui| {
                                let mut enabled = plugin.enabled;
                                let toggle = ui.switch(&mut enabled, "");
                                let toggle = if plugin.abi_ok && !busy {
                                    toggle
                                } else {
                                    toggle.disabled(true)
                                };
                                if toggle.changed() && enabled != plugin.enabled {
                                    actions.push(Action::Toggle {
                                        id: plugin.id.clone(),
                                        enabled,
                                    });
                                }
                            });
                        });
                }
            }

            if let Some(toggling) = self.toggling.as_deref() {
                ui.container(Style::row().w_fill().gap(8.0).items_center())
                    .children(|ui| {
                        ui.spinner();
                        ui.text(format!("正在更新插件 {toggling} 的状态…")).text_sm();
                    });
            }

            ui.text(&self.status).text_sm().muted();
            });
        for action in actions {
            self.apply_action(action);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait_until(
        page: &mut PluginsPage,
        timeout: Duration,
        mut done: impl FnMut(&PluginsPage) -> bool,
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
    fn refresh_loads_and_sorts_the_plugin_list() {
        let mut page = PluginsPage::new();
        page.refresh();
        assert!(page.loading);
        assert!(wait_until(&mut page, Duration::from_secs(5), |page| {
            !page.loading && page.plugins.is_some()
        }));
        let list = page.plugins.as_ref().unwrap();
        assert!(!list.is_empty());
        let builtin_zip = list
            .iter()
            .find(|plugin| plugin.id == "builtin.zip")
            .expect("builtin.zip is listed");
        assert_eq!(builtin_zip.source, "builtin");
        assert!(builtin_zip.abi_ok && builtin_zip.enabled);
        // Built-ins sort ahead of external plugins.
        let first_external = list.iter().position(|plugin| plugin.source != "builtin");
        if let Some(index) = first_external {
            assert!(
                list[..index]
                    .iter()
                    .all(|plugin| plugin.source == "builtin")
            );
        }
        assert!(page.error.is_none());
        assert!(page.status.starts_with("共 "));
    }

    #[test]
    fn failed_toggle_reports_an_error_and_keeps_the_list() {
        let mut page = PluginsPage::new();
        page.plugins = Some(vec![PluginInfo {
            id: "builtin.zip".to_string(),
            name: "ZIP".to_string(),
            version: "0.2.0".to_string(),
            kind: "archive".to_string(),
            capabilities: "read,list,extract".to_string(),
            enabled: true,
            source: "builtin".to_string(),
            abi_ok: true,
        }]);
        page.loaded_once = true;
        page.request_toggle("builtin.zip".to_string(), false);
        assert!(page.toggling.is_some());
        assert!(wait_until(&mut page, Duration::from_secs(5), |page| {
            page.toggling.is_none() && page.error.is_some()
        }));
        assert!(page.error.as_deref().unwrap().contains("停用插件失败"));
        assert!(page.plugins.as_ref().unwrap()[0].enabled);
    }
}
