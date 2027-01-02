# 桌面 UI 风格指南（Tuckvyn Desktop）

本文记录 v0.3 之后的界面基线。实现位于 `apps/tuckvyn-desktop/src`，渲染与控件由 CPUI 0.4.3 提供，
设计参考了 impeccable、ui-ux-pro-max、Refactoring UI 的通用原则：内容优先、层次先于装饰、
强调色克制、颜色全部来自主题令牌。

## 原则

1. **一个主操作**：每个页面/对话框只保留一个 primary 按钮，其余用默认、outline 或 ghost。
2. **用留白与表面分层**：先尝试间距（gap/padding）和 `surface` 卡片区分区域，再考虑边框；
   不使用多余的分隔线和大段说明文字。
3. **颜色只来自主题**：`ui.theme()` 的 `background / surface / muted / border / muted_foreground /
   accent / danger / success` 等字段；不写死颜色值。`view::themes()` 在 CPUI 的
   `Theme::light()` / `Theme::dark()` 上叠加品牌令牌，明暗主题都要渲染验证。
4. **状态完整**：空、加载、错误、成功、禁用都要有清晰的呈现；错误用带图标的行内卡片，
   不用单独的红色徽标孤零零地挂在文字前。
5. **层次靠字重与弱化色**：标题用 `ui.title`，副标题和辅助信息用 `text_sm().muted()`；
   不要用多种颜色区分信息。
6. **文案直接**：按钮动词开头（“打开…”、“开始解压”），说明一句话说完。

## 设计令牌（`view.rs`）

| 令牌 | 值 | 说明 |
| --- | --- | --- |
| `ACCENT` | `0x2563eb` | 单一强调色，用于 primary、选中侧栏项等 |
| `BASE_COLOR` | `BaseColor::Slate` | 中性底色，替换 CPUI 默认的 Zinc |
| `CONTROL_RADIUS` | `8.0` | 控件圆角（CPUI 派生 sm/lg） |
| 界面字体 | `Segoe UI` + CJK 回退 | 见 `view::font_set` |
| 等宽字体 | `Consolas` + CJK 回退 | 预览文本使用 |
| 文本缩放 | `TextScale::System` | 跟随系统 |

`Theme::with_base_color / with_accent / with_radius` 只替换令牌，对比度测试（正文、次要文字、
危险/成功/警告色，浅色与深色）要求均 ≥ 4.5:1。
应用图标属于品牌资产（`assets/branding/`，蓝底白 T 拉链），不随主题重着色，见
[品牌图标规范](brand-icon.md)。

## 外壳布局

- 左侧栏（232 px，`theme.muted` 背景，`p 16`）：
  - 品牌行：应用图标 `ui.image(&brand_icon).size(28, 28).alt("Tuckvyn 图标")`（内嵌 256 PNG）+ “Tuckvyn” + 弱化副标题“压缩管理器”；
  - `ui.sidebar_label("工作区")` + 三个 `ui.sidebar_item`（带图标）：压缩管理、归档浏览、插件；
  - `ui.spacer()` 之后的底部区域：`ui.sidebar_label("外观")` + 主题下拉
    （跟随系统 / 浅色 / 深色）+ 版本号。
- 右侧：
  - 页头（`ui_page_header`）：`ui.title(页面名)` + `text_sm().muted()` 副标题；仅“压缩管理”页
    在右侧放操作按钮（打开…/解压…/新建…/测试/关于），打开…为 primary；
  - `ui.separator()`；
  - 内容区：`padding 20`、`gap 10`，页面自己决定剩余高度的用法。
- 主题切换不再占用页面内容区；旧版把主题下拉放在页头的做法已移除。

## 页面约定

- **压缩管理**：页头承载全部命令；有归档时顶部是 surface 卡片（文件图标 + 名称 semibold +
  “路径 · 摘要”弱化行）；条目表 `h_fill`；空态居中（`ui.empty(...).icon(FileArchive)` +
  描述 + primary 按钮）；最近结果用 surface 小卡片。
- **归档浏览**：无归档时只保留居中空态（避免页头与空态重复按钮）；打开归档后顶部第一行是
  outline 的“打开归档…”按钮 + 路径弱化文本；第二行是归档信息 + 右侧编码下拉；第三行是
  上级/面包屑 + 排序；条目表高 340；提取操作中主按钮按是否有选中项切换（选中→提取选中，
  否则→提取全部），取消提取为 ghost；文本预览放在 surface 卡片内。
- **插件**：没有重复的页面标题行；顶部为一行弱化说明（Info 图标 + 文案）与右侧
  outline “刷新”；表格 `h_fill`、行高 36；底部状态行显示数量/结果；空列表与加载状态居中。
- **对话框**：沿用 `ui.dialog` 默认样式；底部按钮右对齐（取消在左、主操作在右），
  不再使用两端分散的 `justify_between`；错误信息在对话框内联显示。

## 验证

- `cargo test -p tuckvyn-desktop --locked`：逻辑单测 + 无头渲染冒烟
  `headless_smoke_renders_browse_and_plugins_pages`。
- 冒烟测试会在 `target/desktop-smoke/` 写出：`manager-empty.png`、`manager-open.png`、
  `manager-open-light.png`（浅色主题）、`browse-root.png`、`browse-preview.png`、`plugins.png`、
  `dialog-create.png`，并校验 PNG 签名与非空内容；改动布局后先看这些截图再提交。
- 主题令牌测试：`view::tests::brand_tokens_are_applied_to_both_themes` 与既有的对比度测试。
- 品牌图标：`embedded_brand_icon_decodes_at_256` 校验内嵌 PNG 可解码为 256 × 256；`brand-icon.md` 记录了 ICO / ICNS 的结构校验与未验证项。
