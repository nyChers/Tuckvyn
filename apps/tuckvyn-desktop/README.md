# Tuckvyn 桌面端（tuckvyn-desktop）

基于 CPUI 0.4.3 的原生桌面外壳。v0.3 在原有解压/创建/浏览/插件页之上补充了
主题三态、高 DPI 适配与拖出缓存基线（F-13、F-05）。

## 构建与运行

```powershell
. .\scripts\rust-env.ps1          # 或手动设置 CARGO_HOME / RUSTUP_HOME / PATH
cargo build -p tuckvyn-desktop --locked
cargo test -p tuckvyn-desktop --locked
cargo run -p tuckvyn-desktop --locked
```

`mode-rust` 变体：`cargo build -p tuckvyn-desktop --locked --no-default-features --features mode-rust`。
桌面端只调用 `tuckvyn-app` 的既有公开 API（`browse_open_with_secret_and_encoding`、
`ArchiveSession::{encoding,is_encrypted,entries,extract_entry_with,...}`），未改动任何库 crate。

## 主题三态（F-13）

- 左侧栏底部提供 **跟随系统 / 浅色 / 深色** 三态下拉（`ui.sidebar_label("外观")`），选择后立即调用
  `Ui::set_appearance(ThemeMode::to_appearance())` 生效，并写入偏好文件 `theme=system|light|dark`；
  下次启动由 `main.rs` 以 `Options::appearance(prefs.theme.to_appearance())` 应用，同时把
  `view::themes()` 传给 `Options::themes`。
- 颜色全部来自 CPUI 主题：`view::themes()` 在 `Theme::light()` / `Theme::dark()` 上叠加品牌令牌
  （Slate 中性底色、强调色 `0x2563eb`、8 px 控件圆角），不写死各处颜色。`view.rs` 的测试按
  WCAG 2.x 公式独立计算正文、次要文字、弱化文字、危险/成功/警告色与所在背景的对比度，浅色与
  深色主题正文均 ≥ 4.5:1；另有 `brand_tokens_are_applied_to_both_themes` 校验令牌生效。

## 界面结构与视觉规范（v0.3+）

界面采用「左侧栏 + 页头 + 内容区」外壳（实现见 `app.rs::ui_sidebar`、`ui_page_header`）：

- 左侧栏 232 px：品牌区（28 px 应用图标 + Tuckvyn + “压缩管理器”）、工作区导航
  （压缩管理 / 归档浏览 / 插件，各带图标）、底部外观下拉与版本号；
- 右侧页头：标题 + 弱化副标题，仅“压缩管理”页右侧放操作按钮；主题下拉不再占用内容区；
- 内容区统一 padding 20、gap 10；空态、错误行、预览与“最近结果”都使用主题 surface 卡片；
  对话框底部按钮右对齐（取消在左、主操作在右），每个视图只保留一个 primary 操作。

完整原则、令牌与各页面约定见 [docs/design/ui-guidelines.md](../../docs/design/ui-guidelines.md)。
- 跟随系统时由 CPUI 监听系统外观变化（Windows 读注册表 `AppsUseLightTheme` 并接收
  `system_appearance_changed` 事件）自动切换，无需重启。

## 应用图标

- 窗口图标：`main.rs` 用 `include_bytes!` 嵌入 `assets/branding/png/tuckvyn-256.png`，经 `Bitmap::from_png` 解码后传给 `Options::icon`；侧栏品牌区使用同一张位图（解码一次保存在 `DesktopApp.brand_icon`），以 28 px 图像控件绘制。
- Windows 可执行文件图标与版本资源由 `build.rs`（`winresource 0.1.34`，仅 `cfg(windows)` build-dependency）嵌入 `assets/branding/tuckvyn.ico`；非 Windows 构建的 `build.rs` 为空操作，窗口图标仍来自 PNG。
- 图标母版 SVG、PNG 阶梯、ICO / ICNS、生成脚本 `scripts/build-icons.py` 与完整规范见 [品牌图标规范](../../docs/design/brand-icon.md)。

## 高 DPI 与字体回退（F-13）

- CPUI 以逻辑像素布局并按显示器缩放因子绘制；桌面端所有尺寸（表格列宽、行高、窗口最小尺寸、
  对话框）都使用逻辑单位，125% / 150% / 200% 下由 CPUI 统一放大，表格列宽保持弹性，不出现
  固定像素错位。`Options::text_scale(TextScale::System)` 跟随系统文字缩放；`Ui::scale_factor()`
  由 CPUI 在窗口跨显示器移动时自动更新。
- 界面语言为 `zh-CN` 时（`view::font_set`）为 `Options::fonts` 配置显式回退链：界面字体
  `Segoe UI` → `Microsoft YaHei UI` → `Microsoft YaHei` → `SimSun`，等宽字体 `Consolas` →
  `NSimSun` → `SimSun`，并设置 `cjk_language = Some("zh-CN")`，让 CPUI 的文字整形按简体中文
  选择字形、并在缺字时继续回退到系统字体；界面语言为 `en` 时只保留拉丁主字体、不设置
  CJK 语言标记，由系统自动回退兜底。同时把 `Options::locale` 设为 `zh-CN` / `en`，让 CPUI
  自带的确定/取消等文案跟随界面语言。

## 拖出缓存基线（F-05）

CPUI 的 `DragOut::files` 只接受真实文件系统路径，因此 v0.3 采用「先解压到有界缓存，再拖出」
的基线方案（`dragout.rs` + `browse_page.rs` 的拖出区）：

1. 在浏览页选中文件或目录后，后台线程把选中条目解压到私有缓存目录
   `<系统临时目录>/Tuckvyn/dragout/s<会话号>/t<任务号>/<归档内相对路径>`；目录会递归展开为
   完整目录树。解压走 `ArchiveSession::extract_entry_with`（逐条目），带取消令牌与进度。
2. 就绪后选中行即可拖拽：表格行用 `Ui::drag_out(&response, || DragOut::files(paths))` 提供
   缓存中的真实路径，拖到资源管理器/文件管理器后得到与归档内内容一致的文件；拖拽结束后无论
   放下（`DragEnd::Dropped`）还是取消（`DragEnd::Cancelled`）都丢弃该任务并清理缓存目录。
3. **配额**：默认 1 GiB，可在偏好文件用 `drag_cache_quota_mb` 调整（256 MiB–8 GiB，越界自动
   夹紧）；单个任务超过整个配额时在写任何文件前直接拒绝并给出提示；空间不足时按最近最少使用
   （LRU）淘汰旧任务。
4. **清理**：启动时清扫上次遗留的任务目录（`sweep`，每进程一次）；取消、失败、切换归档、
   点击「清理缓存」或窗口退出（`DragoutCache::drop`）都会删除任务目录；缓存根只位于系统临时
   目录下的 `Tuckvyn/dragout` 命名空间，永不写入归档所在目录或解压目标目录，不污染归档。
5. **加密归档**：未解锁的加密归档选中条目时不会开始解压，而是先弹出既有密码对话框（与打开
   加密归档同一流程）；输入正确密码后会话以解锁状态重新打开并自动继续暂存，拖拽过程中不再
   弹密码框；密码错误/取消保持原状并给出状态提示。
6. **错误/取消**：配额不足、IO 失败、取消、密码错误等都在浏览页拖出区的状态行显示；暂存中可点
   「取消拖出」中止；「清理缓存」显示当前占用/配额并可一键清空。
7. **Linux/macOS**：同样使用 `<系统临时目录>/Tuckvyn/dragout` 缓存路径（`std::env::temp_dir()`），
   行为与 Windows 一致；Linux 上若文件管理器拖放协议有额外要求，仍需后续接入原生协议。

缓存路径与偏好文件位置：偏好文件在 `%APPDATA%\Tuckvyn\desktop.ini`（Linux 为
`$XDG_CONFIG_HOME/tuckvyn/desktop.ini` 或 `~/.config/tuckvyn/desktop.ini`）。

## 自动化测试覆盖与未验证项

已自动化（`cargo test -p tuckvyn-desktop --locked`）：

- 主题三态到 `Appearance` 的映射、偏好读写与钳制、WCAG 对比度（浅色/深色正文、次要文字、
  危险/成功/警告色）、CJK 回退链与 `cjk_language` 设置；
- 拖出缓存：配额钳制/默认值、单任务超配额拒绝、LRU 淘汰、`discard`/`clear`/`sweep` 清理目录、
  `Drop` 清理、命名冲突 `name (2).ext` 与非法路径段清洗、真实 zip 选中后暂存出可读文件路径、
  目录递归展开、加密 zip 先解锁再暂存且拖拽中不再弹密码框、取消与过期结果忽略；
- 品牌图标：嵌入的 256 px PNG 可解码为 256 × 256（`embedded_brand_icon_decodes_at_256`）；
- 无头渲染冒烟（`Offscreen` + `cpui::Context` 渲染压缩管理空态/已打开、归档浏览、文本预览、
  插件页、浅色主题与新建对话框，并写出 `target/desktop-smoke/*.png` 供人工查看）。

**未能在本环境自动化验证的 UI 项**（需在带交互桌面的 Windows 上手工确认）：

- 实际从表格行拖到资源管理器/文件管理器后的落盘文件内容一致性与拖拽光标反馈（CPUI 原生
  OLE 拖放需要真实桌面会话）；
- 125% / 150% / 200% 显示缩放下的逐像素截图对比与跨显示器移动时缩放切换；
- 真实系统深色/浅色切换事件驱动「跟随系统」的即时刷新；
- Linux/macOS 下文件管理器拖放兼容性。
