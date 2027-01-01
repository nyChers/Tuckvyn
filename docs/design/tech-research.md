# 技术选型预研：CPUI、Rust 压缩生态与 7z/RAR 边界

- 文档版本：v1.4（2026-12-30；v1.0 于 2026-12-29 首次提交）
- 分支：`docs/design`；范围：仅预研结论，不含产品实现代码
- 证据访问日期：除另注外均为 **2026-12-29**
- 证据标记：**[A]** = 官方文档/源码/注册表/Docs.rs 一手；**[B]** = 仓库自述、自报性能或评审基线（未独立复现）；**[推断]** = 本文判断；**[待验证]** = 本轮未实测，列入 §4 Spike
- 读者：评审员、分析员 A/B、后续实现者

> 读法：先看 §0 结论与 §2.6 决策表；库选型看 §3；风险与验证任务看 §4。每条重要结论在 §6 有链接。

---

## 0. 结论摘要

1. **UI 主方案：Rust + CPUI 0.4.3，锁定版本，仅 UI 壳使用 CPUI。** CPUI 的平台声明（Windows 10、macOS 13、Linux glibc 2.28 均为 Verified）、控件覆盖（虚拟列表/Table/Tree/滚动/右键菜单/文件对话框/拖出）与 Ziplyn 的可运行样本（CPUI 壳；MIT；v1.1.1 2026-12-26；Win/macOS/Linux 均有发布物；可用性/质量未经本机实测；RAR 只读经官方 UnRAR C++）为可行性提供旁证、足以支撑压缩管理器形态；但它仅约 1 个月大、0.x 语义、由单一组织维护，必须按「可替换壳」设计并设退路。（§2）
2. **架构硬约束：`tuckvyn-core`、`tuckvyn-format`、`tuckvyn-security`、`tuckvyn-platform`、`tuckvyn-app` 不依赖 CPUI 或任何具体压缩 crate 的公开类型。** CPUI 只出现在 `tuckvyn-desktop` crate；这样退路成本被限制在 UI 层，而不是整个应用。（§2.6、主设计将细化）
3. **解压不调用各库的 `extract()`/`decompress_file()` 直接落盘。** 统一走自研安全管道：路径规范化校验、**不创建任何符号链接/硬链接条目（P0 起全阶段默认拒绝——唯一口径，见 §3.1）**、Windows 保留名与 ADS 过滤、解压配额、临时目录 + 原子改名。`zip` 安全下限 **>= 9.0.5**（RUSTSEC-2026-0548，patched `>=9.0.5`），锁定 **=9.10.1**。（§3.1、§3.5）
4. **ZIP：`zip` 9.10.1（`default-features = false` + 显式特性）+ `flate2` 1.2.0（纯 Rust 后端）+ `lzma-rust2` 0.27.0 + `lz4_flex` 1.0.1 + `zstd` 0.14.6（默认 C 后端，Rust 后端待验证）**；`zip` 9.10.1 的 **默认特性**（`aes-crypto, bzip2, deflate64, deflate, lzma, ppmd, time, zstd, xz`）中：**`bzip2` 经 `bzip2/default` → `libbz2-rs-sys` 为纯 Rust**（评审员 2026-12-30 更正，本文件 2026-12-30 下载 `bzip2` 0.6.1 源码包核对 `Cargo.toml`：`default = ["dep:libbz2-rs-sys"]`）；名为 `bzip2-rs` 的特性反而启用 `bzip2/bzip2-sys`（C，命名有迷惑性）；`zstd` 默认仍为 C 后端。因此标准版 bzip2 可为纯 Rust（不选 `bzip2-rs` 特性）；纯 Rust 档只需关闭 `zstd`（或待验 `zstd-rs`）——`zip` 用 `default-features = false` + 显式选 `aes-crypto, bzip2, deflate64, deflate, lzma, ppmd, xz, time`（+ 标准版 `zstd` 或待验 `zstd-rs`）（2026-12-30 从 crates.io 下载源码包核对 `Cargo.toml`，[A]）。
5. **7z 写入策略：MVP 用 `sevenz-rust2` 0.30.0（纯 Rust、Apache-2.0）作为唯一默认写入实现，覆盖 LZMA2/AES-256/固实/基础格式。** 其未覆盖或互通失败的能力（多卷、加密头、恢复记录、NTFS 安全描述符等）先通过兼容性测试判定；**不默认引入 7-Zip C++/LGPL 代码**，仅在触发条件满足时作为可选外部后端。（§3.4）
6. **RAR：默认分发不包含 `unrar`（UnRAR C++/restriction）。** 默认 RAR 读取主候选 `rars` 0.13.6（Apache-2.0、自述纯 Rust、自述支持至 RAR 7），**须通过 S-10 的四项门槛（兼容性 + 许可/来源核对 + 算法来源声明 + 法务签署意见）后才能进入 P1 默认构建**（评审员 TR-P1-3）；`unrar` 0.5.8 仅作为独立可选特性/组件，不进默认分发，需法务与许可声明；**RAR 写入不进入产品范围**（`rars` 虽自述可写，但属于年轻实现且 RAR 压缩算法为专有，需单独法务评估）。（§3.3）
7. **`sevenz-rust` 0.6.1（2024-07-17）已由维护者声明不再维护，禁止选用**；必须用 `sevenz-rust2`。`lzma-rs`（2023-01）与 `xz2`（2022-06）同属停更，不选。
8. **统一 MSRV ≥ Rust 1.93**（`sevenz-rust2` 0.30.0 要求；高于 `zip` 1.89、CPUI 1.89、`flate2` 1.67、`lzma-rust2` 1.85、`lz4_flex` 1.81、`zstd` 1.64、`bzip2` 1.82、`libbz2-rs-sys` 待核）。
9. **分发的硬前置**：Windows 代码签名 + SmartScreen 信誉；macOS Developer ID 签名 + 公证；Linux 在 glibc ≤2.28 的旧发行版（Debian 10/AlmaLinux 8 或容器）构建；三平台各自的第三方许可清单（`cargo-about`）与 SBOM。CPUI 只提供打包指引，不自带安装器/更新器。（§5）
10. **未实测项集中在 §4**：CPUI 中文输入/高分屏/大列表/拖放/无障碍，7z 与 RAR 互通矩阵，性能数字。这些是立项后第一批 Spike，必须在写产品代码前拿到数据，不得把自述数字写进验收基线。

---

## 1. CPUI 定位与事实基线

### 1.1 项目与许可

| 项 | 事实（2026-12-29） | 证据 |
|---|---|---|
| 项目 | DEEIX-AI/cpui；定位「Rust 原生桌面应用，CPU 渲染，无浏览器/脚本运行时」 | [A] [README](https://github.com/DEEIX-AI/cpui/blob/dev/README.md) |
| 版本 | `cpui` 最新 **0.4.3（2026-12-21）**；`cpui-desktop` 同为 0.4.3（2026-12-21）；首次发布 0.1.0 约在 **2026-11-28** | [A] [crates.io API](https://crates.io/api/v1/crates/cpui) |
| 热度 | crates.io 下载约 **30,277**；仓库约 **3.1k stars、183 forks、284 commits**（仓库页口径；分析员 A 记录的 API 口径为 3,055 stars / 33 open issues / 13 open PRs，二者以访问时刻为准） | [A] 仓库页、crates.io；[B] A 文档 E33 |
| 许可 | **Apache-2.0**（含专利授权条款）；NOTICE 需保留渲染器源自 Winc 的归属 | [A] 仓库 LICENSE/NOTICE；[A] 分析员 A §6.1 |
| 商标 | `TRADEMARKS.md`：Apache-2.0 仅覆盖代码，不含 CPUI 名称/logo；可称 "built with CPUI"；修改/fork 后分发须改用自有名称，可说 "based on CPUI"，不得暗示官方 | [A] [TRADEMARKS.md](https://github.com/DEEIX-AI/cpui/blob/dev/TRADEMARKS.md) |
| 发布节奏 | 约 1 个月 12 个版本；最新版本仍在修复 Windows 文本渲染与 X11 XIM 输入法崩溃 | [A] [CHANGELOG](https://github.com/DEEIX-AI/cpui/blob/dev/CHANGELOG.md) |
| 版本策略 | `0.minor.patch`：patch 兼容；**minor 可 breaking**；覆盖从 `cpui` 根导出的类型（App/Ui/widgets/Style/Theme/host 层等） | [A] [versioning.md](https://github.com/DEEIX-AI/cpui/blob/dev/docs/versioning.md) |

### 1.2 平台矩阵

| 平台 | 状态（官方 README/Roadmap） | 运行/构建注意 |
|---|---|---|
| Windows 10+ | **Verified**；x86_64 为 README 主测试口径；ARM64 未见声明 → [待验证] | 需 `#![windows_subsystem = "windows"]` 避免控制台窗；v0.4.3 回退到 GDI softbuffer 修复文本渲染回归 |
| macOS 13+ | **Verified** | cargo-packager 生成 `.app`/`.dmg`；公证需付费 Apple Developer 账号；无窗口图标（仅应用图标） |
| Linux glibc 2.28+ | **Verified**（X11/Wayland 均支持，近期多次修复 Wayland/X11 问题） | 依赖 `libX11/xcb/xkbcommon/xkbcommon-x11/wayland-client/fontconfig`；CJK 字体如 `fonts-noto-cjk` 需自行声明下载页提示；发布构建必须在旧发行版/容器（Debian 10 或 AlmaLinux 8），**AppImage 不打包 glibc** |
| iOS 16 / Android 8 | **Experimental**（模拟器）；移动端不在本项目范围 | Android `show_file_dialog` 尚无结果 —— 与桌面范围无关 |

### 1.3 功能能力核查表（面向可执行操作）

| 能力 | 结论 | 证据/API | 风险/待验证 |
|---|---|---|---|
| 高密度归档列表 | **支持**：`Scroll`、虚拟列表、`Table`、`Tree`；README 自述 10 万行滚动约 0.2 ms/帧（未复现） | [A] README；[A] CHANGELOG 0.1.1 长树 100k 项约 3 ms/帧（旧版对比 690 ms） | 实机 100k 行滚动与内存占用 [Spike S-1] |
| 多选与排序 | **组件存在，但多选/列排序非现成一等能力，需在 `Table` 上自建应用态选择模型与排序**（推断） | 控件列表仅见 Table/Tree/List；A 文档亦指出未发现现成多选/排序控件 | 需 Spike 验证 `Table` API 的行响应、键盘范围选择、Shift/Ctrl 多选是否可由应用层组合 [Spike S-2] |
| Tree/Table 展开与嵌套 | **支持**：`Tree`、可折叠、虚拟化；Ziplyn 用 RAII 临时目录做嵌套浏览（样本） | README；Ziplyn README | CPUI 无内建"归档虚拟树"能力，由应用层建扁平可见行模型 |
| 右键菜单 | **支持**：`Context Menu`、`Dropdown Menu`、`Menu Bar`；Ziplyn 已做分组右键 | README；Ziplyn README | 多选状态下的菜单项启用/禁用需自建 |
| 拖入（dropped files） | **支持**：0.1.0 起 received dropped files；后续版本带指针位置 | CHANGELOG | Windows/macOS/Linux 拖入外部路径、非 UTF-8 文件名、目录拖入 [Spike S-3] |
| 拖出（DragOut） | **支持**：`DragOut::text/files/files_later` + `Ui::drag_out`；`files_later(count, prepare)` 适合"先解压再拖出"，0.4.1 引入；Unreleased 将 `prepare` 移到独立线程（#662） | [A] [DragOut docs.rs](https://docs.rs/cpui/0.4.3/cpui/struct.DragOut.html)；CHANGELOG 0.4.1 | 三平台向文件管理器（Explorer/Finder/Nautilus）实际拖出、早期释放、解压期间阻塞窗口；是否依赖 `prepare` 在窗口线程同步执行（0.4.3 文档明确说运行在窗口线程，Unreleased 才改到独立线程）→ **强制 Spike** [S-4]；实现时应预解压到缓存并只拖路径，避免长任务在 `prepare` 内同步跑 |
| 文件对话框 | **支持**：`FileDialog::open_file/open_files/open_folder/save_file`；`Ui::show_file_dialog` + `file_dialog_result(key)`；Linux 经桌面 portal，否则 `zenity`/`kdialog`，都没则 `Unavailable` | [A] [FileDialog docs.rs](https://docs.rs/cpui/0.4.3/cpui/struct.FileDialog.html) | macOS 多文件选择、目录选择、Linux 无 portal 环境的回退 UI 自建；多选仅文件（无 `open_folders`）[S-5] |
| 剪贴板 | **支持**：`Ui::clipboard_text()` 读剪贴板（0.1.3）；iOS 提及 `clipboard_image()` | CHANGELOG | 大文本复制上限、Linux X11/Wayland 剪贴板 [待验证] |
| 无障碍 | **支持**：AccessKit（role/name/state），VoiceOver/Narrator/NVDA/Orca；仅 AT 开启时构建描述；自定义控件需 `aria_role/label/value/range`；测试 harness 可按 role+name 查找 | [A] [accessibility.md](https://github.com/DEEIX-AI/cpui/blob/dev/docs/accessibility.md) | Table/Tree 多选单元格语义、大列表性能表现；移动端 AT 未测试 [S-6] |
| i18n | **支持**：Fluent `.ftl`（feature `i18n`）、内置 en/zh_cn/zh_tw/ja/ko、运行时 `set_language`、`Translations::check` 校验缺失键；CJK/Arabic/Hebrew/Thai/Indic 排版与水平换行、系统 IME | [A] [i18n.md](https://github.com/DEEIX-AI/cpui/blob/dev/docs/i18n.md) | RTL 界面镜像为 Planned；日期/数字区域格式由应用负责 |
| 系统托盘/单实例/全局快捷键 | **可选 `cpui-desktop` 0.4.3**：SingleInstance（Unix socket/Windows 命名管道）、GlobalShortcuts、Tray（macOS NSStatusItem、Windows 通知区、Linux StatusNotifierItem+dbusmenu；GNOME 需扩展） | [A] [desktop.md](https://github.com/DEEIX-AI/cpui/blob/dev/docs/desktop.md) | 托盘需适配 GNOME 扩展缺失；**macOS 的 "Open With"/Dock drop 不在 SingleInstance 上报范围**，文件关联打开需自行处理（或使用其他机制）[S-7] |
| 持久化/设置 | 未见内建设置存储；项目设置、窗口状态需自建（serde + 配置文件） | README/文档目录无 settings 章节 | 自建配置层，不依赖 CPUI |
| 通知 | 可选 `cpui-notify` crate（Roadmap 提及） | Roadmap | 版本/功能待验证；MVP 以内建 Toast 为准 |

### 1.4 打包分发事实（CPUI 官方指引）

CPUI 不自行打包；官方 `docs/distribution.md` 使用 **cargo-packager**：

- macOS：`.app`、`.dmg`；需 Developer ID 签名 + 公证；`minimum-system-version = "13.0"`。
- Windows：NSIS `.exe`(默认当前用户安装免提权) 与 WiX `.msi`；代码签名；SmartScreen 对新证书有信誉期。
- Linux：`.deb`、AppImage、Pacman；运行时依赖见 §1.2；glibc 下限由构建环境决定。
- 图标：应用图标（icns/ico/png）+ 窗口图标（`Options::icon`，PNG 字节）；Windows 无控制台需子系统属性。
- 许可：用 `cargo-about` 生成第三方许可清单随包分发；嵌入字体保留 SIL OFL。
- 更新：**CPUI 不处理已安装应用的就地更新**；可用 `cargo-packager-updater`（需自建签名校验/发布通道）。
- 结论：安装器/签名/更新是我们的工程范围，不是 CPUI 的缺口但需计入里程碑；macOS 仍需独立解决文件关联打开（见 §1.3）。

### 1.5 已知限制与风险（事实 + 推断）

1. **年轻**：0.1.0 至 0.4.3 仅约一个月；minor 可 breaking；**锁定 `=0.4.3`，只接受 0.4.x patch**，升级以回归测试为准。[A]
2. **单一维护组织**：DEEIX-AI；无公开治理/备灾承诺；仓库体量小（284 commits）。[推断：供应中断风险中等]
3. **输入法/渲染近期才修复**：0.4.3 修复 Windows 文本渲染回归、X11 XIM 下 CJK 输入法 panic。对中文用户是核心路径，必须实机回归。[A]
4. **组件不等于产品级控件**：多选/排序/归档树/长任务状态/密码输入框等均需应用层实现；CPUI 只提供绘制与交互原语。[推断]
5. **拖出 `files_later` 语义**：0.4.3 中 `prepare` 在窗口线程同步执行（拖放目标请求时窗口等待），阻塞会冻结 UI；Unreleased 才移到独立线程。设计上禁止在 `prepare` 中执行长解压，改为先解压到缓存。**这是必须按版本验证的行为**。[A] docs.rs + CHANGELOG
6. **文件对话框可用性差异**：Linux 无 portal/zenity/kdialog 时返回 `Unavailable`，需要应用内回退；macOS 把多个过滤器合并为一个。[A] docs.rs
7. **macOS 文件关联**：SingleInstance/desktop 不覆盖 "Open With"/Dock 打开，需要自研 open-file 事件处理或至少登记为已知缺口。[A]
8. **许可义务**：保留 Apache-2.0 LICENSE + NOTICE（Winc 归属）；不得用 CPUI 名/logo 做衍生分发品牌。[A]
9. **升级供应链**：crates.io 包与 GitHub 仓库同源；锁定版本 + `Cargo.lock` + 依赖审计；跟踪 CHANGELOG 中修复项。[推断]

### 1.6 与 Tauri / egui / Iced / Slint 的简要对照（为何不优先）

| 方案 | 版本（2026-12-29 crates.io） | 许可（crates.io） | 形态 | 不优先的理由 |
|---|---|---|---|---|
| **CPUI** | 0.4.3（2026-12-21） | Apache-2.0 | 纯 CPU 立即模式、原生 Rust、自绘控件 | **主选**：Ziplyn（MIT，CPUI 壳 + ziplark-core，三平台发布物，2026-12-30 核）提供同类产品形态可运行的旁证（不构成成熟度证明，未本机实测）；无 webview；包体/内存自述小；已有 Table/Tree/DragOut/文件对话框/AccessKit |
| Tauri | **3.0.0-alpha.7**（2026-12-13） | Apache-2.0 OR MIT | Web 前端 + Rust 后端 | 主线 3.x 仍为 alpha；依赖系统 WebView（WebView2/WKWebView/WebKitGTK）导致三平台渲染/行为差异；需要 JS/HTML 栈；内存/体积通常高于纯 CPU 壳。仅作为"必须 Web UI"时的退路，且应使用 2.x 稳定线 |
| egui | 0.38.1（2026-12-15） | MIT OR Apache-2.0 | 立即模式，GPU 渲染（eframe/wgpu/glow） | 生态成熟，作为**第一退路**：立即模式心智接近 CPUI、迁移成本最低；但非 CPU 渲染、原生控件/无障碍/拖出需额外 crate（rfd/egui_extras/egui_dnd 等），自绘精细度与系统集成不及 CPUI 现成 |
| Iced | 0.14.0（2025-12-07） | MIT | 保留模式，Elm 架构 | 架构更重、控件生态较小；作为**第二退路**（需要保留模式/更稳定框架时） |
| Slint | 1.19.1（2026-11-24） | 未在本次核查（[待验证]；公开信息为 GPLv3/商业/免版税多许可） | 声明式 DSL + 代码生成 | 引入 DSL/代码生成与新许可评估成本；生态与控件覆盖不足以替代 CPUI 现成能力；不优先 |

### 1.7 决策表：CPUI 主选与退路触发

**默认决策（生效）**：UI 壳采用 CPUI `=0.4.3`，`tuckvyn-core`/`tuckvyn-format-*` 等核心与 `tuckvyn-desktop` 物理隔离；每个里程碑对 CPUI 做一次升级窗口评估（只接受 0.4.x patch）。

| 编号 | 触发条件（任一命中即启动退路评估） | 观察方式/时限 | 退路动作 |
|---|---|---|---|
| T1 | Windows/macOS/Linux 任一平台无法构建/稳定启动，或中文 IME/文本渲染/高分屏存在阻塞缺陷，且发布版/主干 **30 天未修复**或连续 2 个 minor 未解决 | Spike S-1/S-2/S-6；CI 三平台 | 冻结 CPUI 版本，切第一退路 egui |
| T2 | 关键能力缺口无法在应用层补齐：拖入/拖出、文件对话框、`Context Menu`、Table 100k 行性能不达标（目标见主设计 §性能） | S-1/S-3/S-4/S-5 | 同上 |
| T3 | 版本升级破坏性变更导致 ≤2 人周内无法完成迁移，或每 2 个 minor 必破坏我们的公共 API 使用面 | 升级评估记录 | 冻结旧版或切退路；把 CPUI 更新纳入技术债登记 |
| T4 | 维护中断：仓库 30 天无提交、release 断供、许可变更或安全事件未响应 | 每月巡检 | 冻结当前版本，启动 egui 迁移评估 |
| T5 | 无障碍要求（Table/Tree 可读、键盘可达）在 CPUI 下无法通过验收 | S-6 + 评审 | 评估补丁/自研 aria 适配；仍不行则切 Iced（原生 AccessKit 集成）或 Tauri |

**退路顺序与迁移成本（[推断]，待迁移 Spike 校准）**：

1. **egui 0.38.x**：同为立即模式，`tuckvyn-desktop` → `desktop-egui` 重写视图层；核心/应用层零改动；预计 2–4 人周（待验证）。
2. **Iced 0.14**：保留模式，需重写视图与消息模型；预计 4–6 人周（待验证）。
3. **Tauri 2.x 稳定线**（不用 3.0 alpha）：若需要 Web 前端生态或团队有前端能力；壳与前端均需新写；预计 6–10 人周（待验证）。
4. **自研/原生扩展 CPUI** 只作为 T2 下的短期修补，不作为长期退路。

> 退路成本可控的**前提**是主设计把全部 CPUI 类型限制在 `tuckvyn-desktop`；`tuckvyn-app` 对外暴露命令/事件/视图模型的 Rust 类型，不暴露 `cpui::Ui`。

---

## 2. Rust 压缩库矩阵（crates.io 2026-12-29）

### 2.1 总表

| crate | 最新版本（发布日期） | 许可证 | 纯 Rust? | 维护/风险 | 本项目角色（决定） |
|---|---|---|---|---|---|
| `zip` | **9.10.1**（2026-12-22）MSRV 1.89 | MIT | 主逻辑纯 Rust；`deflate`=`deflate-zopfli`+`flate2/zlib-rs`（纯 Rust）；`lzma`/`xz`→`lzma-rust2`（纯 Rust）；`bzip2`→`bzip2/default`→`libbz2-rs-sys`（**纯 Rust**）；`bzip2-rs`→`bzip2/bzip2-sys`（**C**，命名有迷惑性）；`zstd`→`zstd` 默认（C zstd-sys）；`zstd-rs`→`zstd/rust-backend`（待验证） | 活跃；2026 年多条 RustSec（§2.5） | **ZIP 读写主库**，锁 `=9.10.1`（安全下限 **>=9.0.5**）；不使用其 `extract()` 落盘；`default-features = false` + 显式特性 |
| `flate2` | **1.2.0**（2026-12-27）MSRV 1.67 | MIT OR Apache-2.0 | 默认 `miniz_oxide` 纯 Rust；可选 `zlib-rs`（纯 Rust）/`zlib`/`zlib-ng`（C） | 活跃 | DEFLATE/gzip 主库，默认纯 Rust 后端 |
| `zstd` | **0.14.6**（2026-12-22）MSRV 1.64 | BSD-3-Clause；仓库 `gyscos/zstd-rs`（与 `zstd-safe` 8.5.0 同步） | **默认绑定 C zstd（zstd-sys，随源码编译）**；crate 有 `rust-backend` feature（成熟度待验证）；另一独立实现 `zstd-rs` 0.1.0（2026-09-28，MIT OR Apache-2.0，MSRV 1.85，Avarok-Cybersecurity，仍早期） | 活跃 | zstd 容器主库；默认 C 后端；`rust-backend`（zstd 0.14 与独立 `zstd-rs` 0.1.0 两条路径）列入 Spike S-8 对比 |
| `zstd-safe` | 8.5.0（2026-12-22） | MIT OR Apache-2.0（待逐 crate 核 LICENSE） | 绑定层 | 活跃 | `zstd` 的传递依赖，边界归入 `zstd` |
| `lzma-rs` | **0.3.0**（2023-01-04） | MIT | 纯 Rust | **停更 3 年** | **不选** |
| `lzma-rust2` | **0.27.0**（见 crates.io）MSRV 1.85 | Apache-2.0 | 纯 Rust（LZMA/LZMA2/LZIP/XZ） | 活跃；与 sevenz-rust2 同作者 | **XZ/LZMA 主库**（替代 xz2/lzma-rs） |
| `liblzma` | 0.4.9（2026-10-19） | MIT OR Apache-2.0 | C 绑定（liblzma） | 活跃；从 xz2 分叉 | 仅作 xz/lzma 兼容性备选，不默认 |
| `xz2` | 0.1.7（2022-06-06） | MIT OR Apache-2.0 | C 绑定 | 停更 | 不选 |
| `bzip2` | **0.6.1**（2025-10-16）MSRV 1.82 | MIT OR Apache-2.0 | **默认 `libbz2-rs-sys` 0.2.8（纯 Rust 重实现，许可 bzip2-1.0.6，MSRV 1.82，2026-12-15）**；可选 `bzip2-sys`（C libbz2，`bzip2-sys` feature 或 `static`）；源码 Cargo.toml 核对：`default = ["dep:libbz2-rs-sys"]`、`bzip2-sys = ["dep:bzip2-sys"]`（2026-12-30 下载 0.6.1 源码包） | 由 trifectatechfoundation 维护（仓库 `trifectatechfoundation/bzip2-rs`） | bzip2 流/BZip2 容器；**默认即纯 Rust**，标准版与 `pure-rust` 档均使用；**禁止启用 `bzip2-sys` 或 zip 的 `bzip2-rs` 特性**（C，且名字有误导） |
| `lz4` | 1.28.1（2025-01-07） | MIT | C 绑定（lz4-sys） | 活跃 | 不选（改用 lz4_flex） |
| `lz4_flex` | **1.0.1**（2026-12-27） | MIT | 纯 Rust | 活跃 | LZ4 frame/block 主库；压缩比低于 C lz4 时用基准判断 |
| `sevenz-rust` | 0.6.1（2024-07-17） | Apache-2.0 | 纯 Rust | **停更**（sevenz-rust2 README 称其 unmaintained） | **禁止选用** |
| `sevenz-rust2` | **0.30.0**（2026-12-22）MSRV **1.93** | Apache-2.0 | 纯 Rust | 活跃；单一维护者 hasenbanck；与 `lzma-rust2` 同作者 | **7z 读写主库**；MSRV 上升到 1.93 |
| `unrar` | **0.5.8**（2025-02-19） | 封装 MIT OR Apache-2.0；内嵌 UnRAR C++ 为 UnRAR restriction | **C++ 绑定**（静态构建，需 C++ 工具链） | 2025-02 后无新版本；需跟踪 RARLAB 更新 | 仅**可选受限组件** `format-rar-unrar`；不进默认分发 |
| `unrar-sys` | 0.5.8（2025-02-19） | 同上 | C++ 绑定 | 同上 | `unrar` 的底层绑定 |
| `rars` | **0.13.6**（2026-12-22）MSRV 1.89 | Apache-2.0（crate 元数据；[待法务核对] 仓库 LICENSE 文本与贡献者来源） | 自述纯 Rust（[待验证] 以 `cargo tree` 确认依赖树无 C/C++ 绑定） | 2026-05 创建、下载约 30 万；README 自述源自 agentic 实验、"could use more testing at volume"；**默认特性含 `write`**（`parallel,recovery,encryption,cjk-names,write`） | **默认 RAR 读取主候选**（过 S-10 四项门槛后进 P1）；**特性子集待 S-10 P-0 核实**（`default-features = false, features = [显式读取子集，候选 parallel/recovery/encryption/cjk-names]`；不得启用 `write`；D-B-R3-2）；RAR 写入不开放 |
| `unar`（crates.io） | 0.1.2（2021-05-15） | MIT | 纯 Rust | 停更；**描述为 unix `ar` 工具，不是 The Unarchiver 的 unar** | **不选**；不能用于 RAR |
| `tar` | **0.4.47**（2026-12-14）MSRV 1.65 | MIT OR Apache-2.0 | 纯 Rust | 活跃（composefs/tar-rs） | TAR 容器主库；只用其 header/entry 解析，落盘走自研安全管道 |
| `ppmd-rust` | **1.6.0**（2026-12-11）MSRV 1.82 | CC0-1.0 OR MIT-0 | 纯 Rust | 活跃（hasenbanck） | 随 `zip` 的 `ppmd`（7z 的 PPMd）引入；保留许可声明 |
| `deflate64` | **0.1.12**（2026-03-23）MSRV 未标注 | MIT | 纯 Rust | 社区维护 | 随 `zip` `deflate64` 特性引入（ZIP 解压 Deflate64 条目）；压缩不开放 |
| `zopfli` | **0.8.4**（2026-10-11）MSRV 1.88 | Apache-2.0 | 纯 Rust | 活跃（zopfli-rs） | 仅在需要最高压缩档时经 `zip` 的 `deflate-zopfli` 使用；P0 只用默认 flate2 档 |
| `cpui` / `cpui-desktop` | 0.4.3（2026-12-21） | Apache-2.0 | 纯 Rust | 年轻（§1） | UI 壳与桌面集成 |

### 2.2 ZIP 相关（读/写/加密/多卷）

- `zip` 9.10.1：ZIP 读写；**自 crates.io 下载 9.10.1 源码包核对 `Cargo.toml`（2026-12-30）**：`default = [aes-crypto, bzip2, deflate64, deflate, lzma, ppmd, time, zstd, xz]`；`deflate = [deflate-zopfli, deflate-flate2-zlib-rs]`；`lzma`/`xz` → `lzma-rust2`；`ppmd` → `ppmd-rust`；`zstd = [dep:zstd]`，`zstd-rs = [zstd, zstd/rust-backend]`；`bzip2 = [dep:bzip2, bzip2/default]`，`bzip2-rs = [dep:bzip2, bzip2/bzip2-sys]`；`legacy-zip = [bitstream-io]`；另有 `aes-crypto`（aes/hmac/pbkdf2/sha1）、`zeroize`、`rayon`、`time`、`nt-time`、`chrono`、`jiff-*`。**分析员 A §8.1 的默认特性清单正确**；`deflate64` 不在 crates.io 版本元数据的 `features` 字段中，但源码 `Cargo.toml` 有 `[dependencies.deflate64]` 可选依赖并在 `default` 中启用（A 的"默认含 deflate64"成立）。[A] zip 9.10.1 源码包 Cargo.toml（下载核对）
- **bzip2 后端更正（评审员 2026-12-30，本文件下载 `bzip2` 0.6.1 源码包复核）**：`zip` 对 `bzip2` 依赖为 `^0.6, default-features = false`；`bzip2` 0.6.1 的 `default = ["dep:libbz2-rs-sys"]`（纯 Rust 重实现），`bzip2-sys = ["dep:bzip2-sys"]`（C）。因此 **`zip` 默认特性 `bzip2` → `bzip2/default` → `libbz2-rs-sys` 纯 Rust**；名为 `bzip2-rs` 的特性才启用 C 的 `bzip2/bzip2-sys`。本文件 v1.0/v1.1 的"bzip2 默认 C、`bzip2-rs` 纯 Rust"均系误判，已更正为：**bzip2 默认纯 Rust；`bzip2-rs` = C，禁止启用**。`libbz2-rs-sys` 0.2.8（2026-12-15）许可字段为 `bzip2-1.0.6`（宽松许可，非 copyleft）。[A] bzip2 0.6.1 Cargo.toml（下载核对）+ crates.io API
- 决定：`zip` 用 `default-features = false`，**标准版**显式启用 `aes-crypto, bzip2, deflate, deflate64, lzma, ppmd, xz, time` + `zstd`（C 后端，S-8 若验证 `zstd-rs`/`rust-backend` 可用则优先切换）；**`pure-rust` 档**启用 `aes-crypto, bzip2, deflate, deflate64, lzma, ppmd, xz, time`，zstd 视 S-8 结果保留 `zstd-rs` 或关闭（关闭后 .zst 容器与 ZIP 的 ZSTD 条目不可用，GUI 显示"本构建不支持"而非静默失败）；两档都**不启用** `bzip2-rs`（C）与 `legacy-zip`（RUSTSEC-2026-0547 面）。`zip` 安全下限 **>= 9.0.5**（RUSTSEC-2026-0548），锁定 **= 9.10.1** 并做篡改/恶意样本回归。
- 加密：ZIP 支持 AES-256 与 ZipCrypto 读取；AES 认证码校验相关公告（RUSTSEC-2026-0545，MEDIUM）要求锁到已修复版本并做篡改样本测试。密码永不落日志。
- 多卷 ZIP：`zip` crate 对跨卷 ZIP 支持有限（**待验证**；若需要，P0 只支持"解压已合并/单卷 ZIP"，分卷读取列 P1/待验证）。

### 2.3 7z（读/写/加密/多卷）

- `sevenz-rust2` 0.30.0 README（[A]）：
  - 编解码器（解压/压缩）：COPY、LZMA、LZMA2、BZIP2、PPMd、BROTLI(*)、DEFLATE(*)、LZ4(*)、ZSTD(*)（带 * 需可选 feature）。
  - 过滤器：BCJ X86/ARM/ARM64/ARM_THUMB/RISC_V/PPC/SPARC/IA64 解压+压缩；BCJ2 仅解压；DELTA 解压+压缩。
  - 加密：`compress_to_path_encrypted`（AES，示例将 `AesEncoderOptions` 置于方法链，再 LZMA2）；`decompress_file_with_password`。
  - 固实：`ArchiveWriter`，`push_source_path`。
  - feature：`aes256`、`bzip2`、`compress`、`deflate`、`lz4`、`zstd`、`brotli`、`ppmd`、`nt-time`、`util` 等（crates.io API）。
- 未在 README 明确、需 Spike 的能力：**加密头（header encryption）**、**多卷/分卷**、恢复记录、NTFS 安全描述符/时间戳保留、BCJ2 压缩、与 7-Zip 26.06/Bandizip 的互通性、超大固实块内存行为、性能。→ §4 Spike S-9。
- `sevenz-rust` 0.6.1 已停更，不考虑；自研 7z 容器成本高（格式/固实/编码器/过滤器），不选择。

### 2.4 RAR 相关（读/写/许可）

**事实**
- `unrar` 0.5.8（muja/unrar.rs）：封装 UnRAR C++（静态构建、需 C++ 工具链）；能力为列出/解压/测试/内存读取，**不能创建 RAR，不支持随机访问，不支持从文件描述符/字节流处理**（A 文档引 README，[B]；crates.io 描述 "list and extract RAR archives"）。底层为 RARLAB UnRAR 源码，受 **UnRAR restriction** 约束。[A] crates.io；[B] A §8.1/E38
- 7-Zip license 原文（[A] 已抓取）：`7z.dll` 主体 LGPL；部分代码为 "LGPL with unRAR license restriction"；unRAR restriction 原文：*"The unRAR sources cannot be used to re-create the RAR compression algorithm, which is proprietary. Distribution of modified unRAR sources in separate form or as a part of other software is permitted, provided that it is clearly stated in the documentation and source comments that the code may not be used to develop a RAR (WinRAR) compatible archiver."* —— 即 UnRAR 派生代码不得用于重建 RAR 压缩算法，且分发须在文档与源码注释中明确声明。
- `rars` 0.13.6（Apache-2.0，自述纯 Rust）：默认特性 `write, parallel, recovery, encryption, cjk-names`（B 2026-12-30 crates.io 字段 E38/E49）；`default-features=false` 同时关闭后四个读向特性，与 S-10 加密/CJK 名/分卷覆盖冲突 → **S-10 P-0 核实显式读取子集，不启用 `write`**（D-B-R3-2）；README 自述 "supports all the archive types I could find … all the way through to RAR 7"，带 Rust 库/CLI/Python/TypeScript 绑定；"It compresses slower than WinRAR in the general case, but is faster to unpack. It could use more testing at volume, too."；作者文档给出 RAR14..RAR70 写入器能力表（含密码、加密头、恢复记录、分卷、内存限制）；创建于 2026-05（crates.io `created_at` 2026-05-13），下载约 30.6 万，P0 前仍属年轻实现。[A] rars README、writer-limits.md、crates.io
- crates.io `unar` **不是** RAR 解压器：描述为 "Cross platform implementation of the unix ar utility"，最后更新 2021-05-15，停更。The Unarchiver 的 `unar` CLI 是另一项目（LGPL 系），本次未核查其许可证/能力 → [待验证]；不纳入默认依赖。
- Ziplyn 与 ZipLark 均用官方 UnRAR/libunrar 做 RAR 解压，不做 RAR 创建（[B] 两者 README）。
- 分析员 A 的判断 J4「短期内 RAR 只能读不能写，且须承担 UnRAR 许可义务」：**前半句在"使用 UnRAR 派生代码"前提下成立，但非普适**——`rars`（独立纯 Rust 实现，Apache-2.0）自述可写 RAR；鉴于其成熟度与 RAR 算法专有性，**产品上仍不开放 RAR 写入**，A 的结论在产品范围上采纳，事实表述需修正。[A] rars README；[推断]

**决定**
1. **默认分发（官方二进制/安装包）**：RAR 只读；读取后端优先 `rars`（Apache-2.0），**需通过 Spike S-10 的四项门槛**：①兼容性（RAR3/4/5/7、固实、加密、分卷、损坏包；与 WinRAR/7-Zip 样本比对，正确率 ≥99% 且无静默错误）；②许可与来源核对（crate LICENSE 与仓库 LICENSE 一致、贡献者/代码来源可追溯、非 UnRAR 派生）；③纯 Rust 声明验证（`cargo tree` 无 C/C++ 构建依赖、可复现构建；依赖用 `default-features = false, features = [显式读取子集]` 且不含 `write`，写入面以 `cargo tree -e features`/编译断言证明；特性作用以 `cargo metadata`+源码核实后冻结——D-B-R3-2）；④算法/专利与法务签署意见（RAR 算法专有；rars 自述独立实现需法务确认可分发）。**四项全部通过才进 P1 默认构建**；任一未通过，默认分发**不提供 RAR 读取**（GUI 对 RAR 显示"此格式需可选组件，未随附"），不静默降级、不把 RAR 计为已支持格式。**但 RAR 读取是替代 Bandizip 的迁移硬门槛（A D-P1-5）**：不得以"两条路径都失败就永久砍掉 RAR"收场——此时自动转入**路径 2**：以 `unrar` crate 或带 UnRAR restriction 的 unRAR 8.x 作为**安装器显式可选的独立组件**（用户勾选、不进默认二进制、随附 UnRAR 许可文本与 restriction 声明、法务签字），并把"默认构建不含 RAR 读取"写入发布说明与替代定位的已知缺口；若法务也否决路径 2，必须回到产品/用户层重新确认"替代 Bandizip"目标是否成立，而不是静默降级。
2. **可选受限组件**：`unrar` 0.5.8 放在独立 crate/feature `format-rar-unrar`，**不在默认发行构建中启用**；启用构建须：随包附 UnRAR 许可文本、在 README 与源代码注释写明"不得用于开发 RAR 兼容压缩器"、法务确认；不在默认安装器/商店包内。
3. **RAR 写入不进入 P0/P1/P2 产品范围**（rars writer 不暴露给用户；如未来考虑，需单独法务评估与兼容性测试）。
4. `unar`（crates.io）不选用；The Unarchiver `unar` 命令行若用作外部回退，许可证与分发方式需另核 [待验证]。

### 2.5 安全公告（与选型直接相关）

| 公告 | 级别 | 内容 | 修复版本 | 来源 |
|---|---|---|---|---|
| 公告（发布日） | 级别 | 内容 | 修复版本 | 来源 |
|---|---|---|---|---|
| RUSTSEC-2025-0168（2025-03-16） | HIGH | `zip` 路径规范化错误导致任意文件写（unaffected `<1.3.0`） | `>= 2.3.0` | [A] RustSec advisory-db（评审员 2026-12-29 抓取）；[rustsec.org](https://rustsec.org/advisories/RUSTSEC-2025-0168.html) |
| **RUSTSEC-2026-0369**（**2026-10-10**） | **9.1 CRITICAL** | `ZipStreamReader::extract()`/`ZipArchive::extract()` 通过符号链接应用 Unix 权限，未限制目标在解压目录内（权限提升） | `>= 9.0.0` | [A] [rustsec.org](https://rustsec.org/advisories/RUSTSEC-2026-0369.html)；本文件 v1 误记发布日期 10-17，已按评审员抓取更正 |
| RUSTSEC-2026-0367（2026-10-09） | HIGH | `extract()` 保留 SUID/SGID 位提权 | `>= 9.0.0` | [A] RustSec advisory-db（评审员抓取） |
| RUSTSEC-2026-0368（2026-10-09） | HIGH | `extract()` 创建指向目标外的符号链接 | `>= 9.0.0` | [A] 同上 |
| RUSTSEC-2026-0429（2026-10-22） | HIGH | 大声明 size 符号链接导致 abort | `>= 9.0.0` | [A] 同上 |
| RUSTSEC-2026-0546（2026-10-22） | HIGH | `extract()` 经绝对/链式符号链接写到目标外（unaffected `<7.2.0`） | `>= 9.0.0` | [A] 同上 |
| RUSTSEC-2026-0547（2026-10-22） | HIGH | legacy-zip Shrink/Reduce/Implode 预分配 DoS（CVE-2026-115907；unaffected `<5.1.0`；由 `legacy-zip` 特性面引入，默认关闭） | `>= 9.0.0` | [A] 同上 |
| **RUSTSEC-2026-0548**（**2026-10-17**；别名 CVE-2026-115905） | HIGH | 本地头文件名与中央目录文件名不一致（解析差异） | **`>= 9.0.5`**；**修复为 opt-in**：`ZipStreamReader::enforce_header_consistency(true)` / `ZipReadOptions::enforce_header_consistency(true)`，默认关闭，**仅升级不改变 ZipStreamReader 行为**（[A] [RustSec-0548](https://rustsec.org/advisories/RUSTSEC-2026-0548.html)） | **安全下限以本条为最严：`>= 9.0.5`**；若使用 `ZipStreamReader` 必须显式开启 `enforce_header_consistency(true)` |
| RUSTSEC-2026-0545（**2026-10-22**） | MEDIUM（CVSS 6.5） | AES 条目未校验认证码；**影响 AES 条目读取路径**（`by_name_decrypt` 等，`aes-crypto`），**不止 `extract()`** | **`>= 9.0.0`**；提前 EOF / 空 AES 条目不得提交明文 | [A] 评审员 2026-12-30 抓取 [RustSec-0545](https://rustsec.org/advisories/RUSTSEC-2026-0545.html) 原文（Patched >=9.0.0）；分析员 A 复核一致（2026-12-30） |
| RUSTSEC-2026-0547 | — | legacy-zip 面（分配/解析） | `>= 9.0.0`（unaffected <5.1.0） | 已禁用 `legacy-zip`，不适用 |

**结论**：即便使用修复版 `zip`，产品层**也不调用 `extract()`/`extract_file()`/`extract_unwrapped()`**，而是自己消费每个 entry 的受限读取流并写入我们自己验证过的目标路径；安全下限 **`zip >= 9.0.5`**、锁定 **`= 9.10.1`**，`cargo-audit`/`cargo-deny` 进 CI。上表 9 条的修复版本均已按 RustSec advisory-db 原文填全（0545 由评审员 2026-12-30 抓取原文核实，分析员 A 同日复核）。**安全要求补充**：①`zip` 下限 `>= 9.0.5`、锁 `= 9.10.1`；②`ZipStreamReader` 路径必须显式 `enforce_header_consistency(true)`（opt-in，不设即仍脆弱）；③0545 在 AES 读取路径（`aes-crypto`），不调用 `extract()` 不足以免除；实现层须对 AES 条目校验认证码，篡改/截断/空 AES 样本进回归；④`legacy-zip` 特性禁用。

### 2.6 7z 写入策略对比与决定

| 方案 | 许可/复杂度 | 能力完整性 | 性能 | 决定 |
|---|---|---|---|---|
| **A. `sevenz-rust2` 0.30.0（纯 Rust）** | Apache-2.0；无 C++ 工具链；MSRV 1.93；单维护者 | LZMA2/AES/solid/主要编解码器；多卷/加密头/恢复记录等未证实 | 未实测（Spike S-9） | **默认且唯一默认写入实现**；P0 仅开放 LZMA2+AES-256 基础创建 |
| B. 自研 7z 容器 + 编码器 | 工作量最大（格式/固实/过滤器/MT） | 可控但周期长 | — | 不选（除长期 fork/上游贡献） |
| C. 封装 7-Zip C++（7z.dll/源码） | LGPL2.1+（含 unRAR restriction 片段）；静态链接/修改触发重链接义务；C++ 构建繁重；体积大 | 最完整（与 7-Zip 26.06 对齐） | 原生优化、可靠 | **不默认**；触发条件（见下）后作为**可选外部后端** |
| D. 外部 7z CLI（用户自装） | 依赖用户安装；GPL/LGPL 义务在分发 7z 二进制时产生 | 完整 | 进程启动开销 | 仅作"疑难包重试"的 P2 可选路径，不作默认 |

- **触发 C 的条件**：Spike S-9 显示 `sevenz-rust2` 在 P0 必需场景（7-Zip 26.06 与 Bandizip 生成的 LZMA2/AES 单卷包）互通失败率 > 0，或出现无法接受的数据损坏/性能差距；且上游 30 天内无修复路径。实现方式：动态加载 `7z.dll`/`lib7z` 或独立 helper 进程，源码/license 随包，避免静态链接进主二进制；构建默认不启用。
- **不把 7-Zip C++ 作为默认后端的原因**：主诉是纯 Rust 优先、许可简单、构建可移植；7z 写入的主力格式 LZMA2/AES/solid 已被 `sevenz-rust2` 覆盖，先以互通测试说话。

---

## 3. 未实测项与 Spike 清单（不写实现代码）

> 优先级：P0 级 Spike 在实现第一个特征前完成；每个 Spike 产出可复查的脚本/样本/数据，记录在 `docs/spikes/`（后续实现阶段）。

| ID | 目的 | 方法要点 | 通过标准（建议初值，主设计再定） |
|---|---|---|---|
| **S-1** | CPUI 大列表/虚拟滚动/高 DPI/中文文本 | 构造 100k 行 Table/Tree；Windows 125%/150%/200% 缩放、macOS Retina、Linux Wayland+X11 | 100k 行滚动 P99 帧时间 ≤ 16.7 ms、内存可接受（目标 < 200 MB RSS）；中文无豆腐块/截断异常 |
| **S-2** | Table/Tree 多选、排序、键盘导航 | 在 Table 上实现选择模型原型 | Ctrl/Shift 范围选择、全选、排序后选中态保持、键盘可达、无障碍名称正确 |
| **S-3** | 拖入与文件对话框 | 三平台拖入文件/多文件/非 UTF-8 名；`open_files`、`open_folder`、`save_file`；Linux 无 portal 的回退 | 三平台全部成功或明确 Unavailable 时有应用内回退；无弹窗/阻塞 |
| **S-4** | 拖出（`DragOut`） | 0.4.3 下 `files`/`files_later` 拖到 Explorer/Finder/Nautilus；解压缓存路径；拖放目标在解压中请求 | 不冻结 UI（`prepare` 不承担长解压）；三平台拖出成功；释放流程不残留临时文件 |
| **S-5** | macOS 文件关联打开 | 检查 SingleInstance/desktop 能力边界；验证 `open -a`/Dock drop 事件方案 | 双击 `.zip`/拖 Dock 能打开目标归档；失败则登记为已知缺口并设 P1 |
| **S-6** | 无障碍 | NVDA/VoiceOver/Orca 读 Table 行与选择状态；键盘全流程 | 主要任务可仅键盘完成；行名称/选中态可读 |
| **S-7** | 系统托盘/单实例 | `cpui-desktop` 0.4.3 在三平台；GNOME 无扩展时 | 可选功能；托盘缺失时降级不崩溃 |
| **S-8** | 解压安全管道与编码器后端 | Zip 炸弹/路径穿越/符号链接/ADS 样本；flate2 rust_backend 与 zlib-rs、zstd C vs `zstd/rust-backend` vs 独立 `zstd-rs` 0.1.0、bzip2 纯 Rust（libbz2-rs-sys）正确性与性能 | 恶意样本 100% 被拦截；基准数据（解压/压缩 MB/s、RSS）；后端选定 |
| **S-9** | 7z 互通与能力 | 与 7-Zip 26.06/Bandizip 生成的 LZMA2/AES/solid/多卷/加密头包互测；7z 创建后由两者打开；性能对比 | P0 必需场景 100% 互通；未覆盖能力有明确降级/禁用策略 |
| **S-10** | RAR 读取入门槛（四项，缺一不进默认构建） | ①兼容性：`rars` vs `unrar`（对照）对 RAR3/4/5/7、固实、加密、分卷、损坏包样本（语料 N≥300 归档、定义见 05 §4），校验和/字节级一致；②许可与来源：crate LICENSE 与仓库 LICENSE 文本一致、提交者/代码来源可追溯、非 UnRAR 派生；③纯 Rust：`cargo tree` 无 C/C++ 构建依赖且依赖特性不含 `write`；④法务/专利：算法专有与分发意见（书面签署） | 四项全过：兼容性 ≥99% 归档零静默错误且无 panic/越界、许可来源核对通过、纯 Rust 验证通过、法务签署意见；任一未过 → 默认构建不含 RAR 读取（显示"未随附"），转 05 §3 路径 2（opt-in `unrar` 独立组件，法务签字）；**通过前不得称"纯 Rust RAR 读取"** |
| **S-11** | 依赖安全审计 | `cargo-audit`/`cargo-deny` 对锁文件跑一遍；核对 zip 全部 2026 公告修复版本；C 库 CVE 订阅 | 0 个 unpatched 高/危；许可白名单通过 |
| **S-12** | 性能基线（相对竞品） | ZIP/7z 压缩与解压吞吐、CPU、RSS、取消延迟（1 GiB 数据集）对比 7-Zip/Bandizip/NanaZip（同机） | 解压吞吐 ≥ 7-Zip 的 70%；取消 ≤ 100 ms；峰值内存可控（主设计细化） |
| **S-13** | 打包与签名 | cargo-packager 产物在干净虚拟机启动；macOS 公证；Windows 签名/SmartScreen；Linux glibc 2.28 构建 | 三平台安装包可启动并完成打开归档冒烟 |

> 说明：S-1 的帧时间与 S-12 的吞吐是**待实测目标**，不是既成事实；CPUI 官方自述的"0.2 ms/帧、28 MB 空闲"等数字仅作先验参考，不得写成验收承诺。

---

## 4. 关键约束、许可合规与供应链（预研结论）

### 4.1 许可边界

| 组件 | 许可 | 义务/边界 |
|---|---|---|
| CPUI / cpui-desktop | Apache-2.0 + NOTICE | 随分发保留 LICENSE + NOTICE（Winc 归属）；衍生分发改名、不用 CPUI logo；"About/第三方许可"页可查 |
| zip / flate2 / lzma-rust2 / lz4_flex / sevenz-rust2 / rars | MIT 或 Apache-2.0 | 保留版权/许可；Apache-2.0 保留 NOTICE（如上游提供）；`cargo-about` 生成清单 |
| zstd（C，zstd-sys 内嵌）/ libbz2-rs-sys（纯 Rust） | BSD-3-Clause / MIT OR Apache-2.0（bzip2 封装）+ bzip2-1.0.6（libbz2-rs-sys 自身许可） | 包装器许可 ≠ 底层许可：zstd 随包静态编译 C 源码须附 BSD 声明并记录 zstd C 版本；**bzip2 默认路径为纯 Rust `libbz2-rs-sys`，须随包附其 `bzip2-1.0.6` 许可文本与署名**；若启用 `bzip2-sys`（C）则另附 C libbz2 声明 |
| unrar（可选） | UnRAR restriction | 不进默认分发；文档与源码注释双声明"不得用于开发 RAR 兼容压缩器"；随包附 UnRAR 许可；法务复核 |
| 7-Zip（仅可选外部后端） | LGPL2.1+ / BSD / unRAR restriction 片段 | 不静态链接进主二进制；动态加载或独立进程；随附许可与源码获取指引 |
| rars | Apache-2.0（[待法务核对] LICENSE 文本/贡献者来源） | 自述纯 Rust（S-10 验证）；RAR 写入不开放；若开放需另行法务评估；**包装器/仓库许可 ≠ 算法许可**：S-10 第④项须有法务对 RAR 专有算法与分发边界的签署意见 |

### 4.2 打包与签名

- Windows：NSIS（当前用户免提权）优先；`msi` 供企业分发；代码签名（EV/云签名），SmartScreen 信誉需时间积累。
- macOS：Developer ID 签名 + 公证（付费账号），cargo-packager 支持强制运行时；Apple Silicon + Intel（arm64 / x86_64 分别构建或 lipo）。
- Linux：`.deb` + AppImage（可选 Pacman）；glibc 2.28 基线；CJK 字体依赖在下载页提示。
- 更新：自建更新检查（HTTPS + 签名校验 + 可关闭）；`cargo-packager-updater` 评估；不静默上传任何信息。
- SBOM：`cargo-cyclonedx`/`cargo-about` + `Cargo.lock`；CI 运行 `cargo-audit`、`cargo-deny`。

### 4.3 对分析员 A v1 的事实校正（提前告知，task-4 评审意见正式化）

1. **RAR 写入**：A 的 J4 将"RAR 只能读不能写"当作普适事实；实际 `rars` 0.13.6（Apache-2.0，纯 Rust）自述可写 RAR（RAR14..RAR70，含加密/分卷/恢复记录的写入器能力表）。产品范围仍保持**不开放 RAR 写入**，但理由应是成熟度 + 专有算法/法务风险，而非"技术上不可能"。来源：[rars README](https://github.com/bitplane/rars/blob/master/README.md)、[writer-limits.md](https://github.com/bitplane/rars/blob/master/docs/writer-limits.md)。
2. **`unar` 混淆**：crates.io 的 `unar` 0.1.2 是 unix `ar` 工具（2021 停更），与 The Unarchiver 的 `unar` CLI 无关；不能用它解压 RAR。A 的 §8.1 未列 `unar`，但 §11.2 第 12 项问"The Unarchiver 的 unar 与 RAR 支持"，需在修订时明确区分。
3. **`deflate64`**：A §8.1/§8.2 的默认特性清单正确——`deflate64` 是 `zip` 9.10.1 的默认特性（源码 `Cargo.toml` 核对，2026-12-30）。本预研 v1.0 曾误称"未见"，此处更正。
4. **CPUI 拖放**：A §9.2 称"控件列表中没有独立 Drag & Drop 控件，Ziplyn 的拖放是自实现（DragOut）"——CPUI 0.4.x 官方已提供 `DragOut`（0.4.1 增加 `files_later`）与 dropped files 输入，不是 Ziplyn 自造；但 0.4.3 中 `files_later` 的 `prepare` 在窗口线程同步执行，仍需要按 Spike S-4 验证。A 的结论"需实测"采纳，事实表述需更新。
5. **bzip2 后端（二次更正，最终口径）**：`bzip2` 0.6.1 `default = ["dep:libbz2-rs-sys"]`，`libbz2-rs-sys` 是纯 Rust 重实现（许可 bzip2-1.0.6）；`zip` 默认特性 `bzip2` → `bzip2/default` → **纯 Rust**；名为 `bzip2-rs` 的特性才启用 `bzip2/bzip2-sys`（C）。本预研 v1.0 称"`bzip2-rs` 是纯 Rust 路径"、v1.1 称"默认是 C"均误，现按 2026-12-30 下载 `bzip2` 0.6.1 源码包核对结果更正（评审员同日独立复核一致）。设计改为：**标准版与 `pure-rust` 档均用默认 `bzip2` 特性（纯 Rust），禁止 `bzip2-rs`**；`pure-rust` 档唯一需关闭/替换的是 zstd（待 S-8）。
6. **CPUI API/平台**：补充 `FileDialog::open_files/open_folder/save_file`、Linux portal/zenity/kdialog 回退、`cpui-desktop` 单实例/托盘、macOS 文件关联缺口、cargo-packager 全流程与许可清单要求（A 已覆盖部分，主设计补齐）。

---

## 5. 推荐组合（预研结论，供主设计引用）

```
UI 壳            cpui = "=0.4.3"（+ cpui-desktop 0.4.3 可选）        Apache-2.0
应用/编排        自研 tuckvyn-app（命令/任务/事件/视图模型，无 UI 类型）
核心/容器        自研 tuckvyn-core + tuckvyn-format                 —
ZIP              zip =9.10.1（default-features=false + 显式特性）+ flate2 1.2.0（纯 Rust）
                 + lzma-rust2 0.27（纯 Rust）+ lz4_flex 1.0.1（纯 Rust）
                 + bzip2 0.6.1（默认纯 Rust libbz2-rs-sys）            MIT/Apache/BSD-3/bzip2-1.0.6
                 + zstd 0.14.6（标准版 C；pure-rust 档待 S-8 换 rust-backend 或关闭）
7z               sevenz-rust2 0.30.0（纯 Rust，MSRV 1.93）           Apache-2.0
TAR              tar 0.4.47（纯 Rust）                                MIT OR Apache-2.0
RAR 读取(默认)    rars 0.13.6（通过 S-10 后）                         Apache-2.0
RAR 读取(可选)    unrar 0.5.8（C++，UnRAR restriction，不进默认分发）  MIT/Apache + UnRAR
安全/平台        自研 tuckvyn-security + tuckvyn-platform（无 CPUI、无格式库类型）
```

- 统一 MSRV：**Rust 1.93+**（因 `sevenz-rust2` 0.30.0；若需降级 MSRV，只能降级 sevenz-rust2，需重新评估，不优先）。
- 依赖引入规则：默认构建不启用 `unrar`；不启用 `zip` 的 `legacy-zip`、`bzip2-rs`；标准版与 `pure-rust` 档的唯一后端差异是 zstd（`libbz2-rs-sys` 纯 Rust 已核实）；`tar`、`ppmd-rust`、`deflate64`、`zopfli` 已于 2026-12-30 补齐版本/许可（见 §2.1），`libbz2-rs-sys` 许可文本与 `zstd-rs` 可用性保留为待验证。

---

## 6. 证据链接表（访问 2026-12-29）

| ID | 内容 | 链接 | 类型 |
|---|---|---|---|
| C-01 | CPUI 仓库/README（平台、控件、性能自述、构建要求） | https://github.com/DEEIX-AI/cpui | A |
| C-02 | CPUI CHANGELOG（0.1.0–0.4.3 与 Unreleased） | https://github.com/DEEIX-AI/cpui/blob/dev/CHANGELOG.md | A |
| C-03 | CPUI 打包分发指引（cargo-packager、签名/公证、Linux 依赖、许可清单、更新） | https://github.com/DEEIX-AI/cpui/blob/dev/docs/distribution.md | A |
| C-04 | CPUI 桌面集成（单实例/全局快捷键/托盘/平台限制） | https://github.com/DEEIX-AI/cpui/blob/dev/docs/desktop.md | A |
| C-05 | CPUI 版本策略（0.minor.patch、breaking 规则） | https://github.com/DEEIX-AI/cpui/blob/dev/docs/versioning.md | A |
| C-06 | CPUI 无障碍（AccessKit 支持范围） | https://github.com/DEEIX-AI/cpui/blob/dev/docs/accessibility.md | A |
| C-07 | CPUI i18n（Fluent、内置语言、RTL 状态） | https://github.com/DEEIX-AI/cpui/blob/dev/docs/i18n.md | A |
| C-08 | CPUI 商标政策 | https://github.com/DEEIX-AI/cpui/blob/dev/TRADEMARKS.md | A |
| C-09 | CPUI Roadmap（Planned 项与桌面 crate 边界） | https://cpui.io/guides/roadmap/ | A |
| C-10 | `FileDialog` API 文档（open_files/open_folder/save_file；Linux 回退） | https://docs.rs/cpui/0.4.3/cpui/struct.FileDialog.html | A |
| C-11 | `DragOut` API 文档（files/files_later 语义） | https://docs.rs/cpui/0.4.3/cpui/struct.DragOut.html | A |
| C-12 | CPUI crates.io 元数据（0.4.3、下载、许可） | https://crates.io/crates/cpui | A |
| C-13 | cpui-desktop crates.io 元数据（0.4.3） | https://crates.io/crates/cpui-desktop | A |
| Z-01 | `zip` crates.io（9.10.1、MIT、feature 列表） | https://crates.io/crates/zip | A |
| Z-02 | RUSTSEC-2026-0369（CVSS 9.1，修复 >=9.0.0） | https://rustsec.org/advisories/RUSTSEC-2026-0369.html | A |
| Z-03 | `flate2` crates.io（1.2.0、MIT OR Apache-2.0） | https://crates.io/crates/flate2 | A |
| Z-04 | `zstd` crates.io（0.14.6、BSD-3-Clause、`rust-backend` feature） | https://crates.io/crates/zstd | A |
| Z-05 | `bzip2` crates.io（0.6.1、MIT OR Apache-2.0、feature） | https://crates.io/crates/bzip2 | A |
| Z-06 | `lz4_flex` crates.io（1.0.1、MIT） | https://crates.io/crates/lz4_flex | A |
| Z-07 | `lzma-rust2` crates.io（0.27.0、Apache-2.0、MSRV 1.85） | https://crates.io/crates/lzma-rust2 | A |
| Z-08 | `liblzma` 0.4.9 / `xz2` 0.1.7 / `lzma-rs` 0.3.0 crates.io | https://crates.io/crates/liblzma 、https://crates.io/crates/xz2 、https://crates.io/crates/lzma-rs | A |
| Z-09 | `sevenz-rust` 0.6.1（2024-07-17，停更） | https://crates.io/crates/sevenz-rust | A |
| Z-10 | `sevenz-rust2` 0.30.0 crates.io（Apache-2.0、MSRV 1.93、features） | https://crates.io/crates/sevenz-rust2 | A |
| Z-11 | `sevenz-rust2` README（编解码器矩阵、AES、固实、特性） | https://github.com/hasenbanck/sevenz-rust/blob/main/README.md | A |
| Z-12 | `rars` 0.13.6 crates.io（Apache-2.0、MSRV 1.89、创建于 2026-05） | https://crates.io/crates/rars | A |
| Z-13 | `rars` README（RAR14–RAR70 读写、自述局限） | https://github.com/bitplane/rars/blob/master/README.md | A |
| Z-14 | `rars` writer-limits（写入能力/内存边界） | https://github.com/bitplane/rars/blob/master/docs/writer-limits.md | A |
| Z-15 | `unrar` 0.5.8 / `unrar-sys` 0.5.8 crates.io（MIT OR Apache-2.0 封装） | https://crates.io/crates/unrar 、https://crates.io/crates/unrar-sys | A |
| Z-16 | `unar` 0.1.2 crates.io（unix `ar` 工具，2021 停更） | https://crates.io/crates/unar | A |
| Z-17 | 7-Zip License（LGPL + unRAR restriction + BSD） | https://www.7-zip.org/license.txt | A |
| Z-18 | 7-Zip 官网（26.06，2026-11-06） | https://www.7-zip.org/ | A |
| Z-19 | Ziplyn 仓库（MIT LICENSE、README、releases）：Rust+CPUI 壳+ziplark-core；v1.1.1（2026-12-26）；Win/macOS/Linux 发布物；RAR 经官方 UnRAR C++ 只读 | https://github.com/Astral-Yang/ziplyn | A/B（B 2026-12-30 抓取 LICENSE/API/README/releases；本机未实测） |
| Z-20 | Tauri crates.io（3.0.0-alpha.7） | https://crates.io/crates/tauri | A |
| Z-21 | egui crates.io（0.38.1） | https://crates.io/crates/egui | A |
| Z-22 | iced crates.io（0.14.0） | https://crates.io/crates/iced | A |
| Z-23 | slint crates.io（1.19.1） | https://crates.io/crates/slint | A（许可待核） |
| R-01 | 评审框架 `review/review-framework.md`（zip 多条 RustSec、unRAR 边界、AC 清单） | 本地：D:\Code\ZIP\review\review-framework.md | B |
| A-01 | 分析员 A v1 `docs/analysis-a/competitor-analysis.md`（竞品/许可/生态/CPUI 专项） | 本地分支 docs/analysis-a（m00165 报告 HEAD c719bc8） | B |
| Z-24 | `bzip2` 0.6.1 源码包 Cargo.toml（`default=["dep:libbz2-rs-sys"]`、`bzip2-sys` 可选）与 `libbz2-rs-sys` 0.2.8 crates.io（许可 bzip2-1.0.6、MSRV 1.82） | https://crates.io/crates/libbz2-rs-sys | A（2026-12-30 下载核对） |
| Z-25 | `tar` 0.4.47 / `ppmd-rust` 1.6.0 / `deflate64` 0.1.12 / `zopfli` 0.8.4 crates.io 元数据 | https://crates.io/crates/tar 等 | A（2026-12-30 核） |
| Z-26 | RustSec advisory-db 抓取（2025-0168、2026-0367/0368/0369/0429/0546/0547/0548 修复版本） | `review/tech-research-review.md`（分支 `review/notes` @ 1084d13，评审员 2026-12-29 抓取）；0545 原文 https://rustsec.org/advisories/RUSTSEC-2026-0545.html | A（0545）/B（其余，2026-12-29） |

---

## 7. 修订记录

| 版本 | 日期 | 变更 | 依据 |
|---|---|---|---|
| v1.0 | 2026-12-29 | 首次提交：CPUI 评估与决策表；压缩库矩阵（zip/flate2/zstd/lzma/liblzma/bzip2/lz4/sevenz-rust/sevenz-rust2/unrar/unar/rars）；7z 写入策略；RAR 边界；安全/性能 Spike；许可与分发约束；对分析员 A v1 的事实校正 | 见 §6 链接 |
| v1.1 | 2026-12-30 | 核对 `zip` 9.10.1 源码包 `Cargo.toml`：更正 §0.4、§2.1、§2.2、§4.3-3/5 关于 `deflate64`（确认在默认特性）与 `bzip2-rs`（实际启用 `bzip2/bzip2-sys` C 后端，非纯 Rust 路径）的表述；§5 组合改为 `default-features = false` + 显式特性，区分为标准版与 `pure-rust` 档 | zip 9.10.1 crates.io 源码包 Cargo.toml（2026-12-30 下载核对） |
| v1.3 | 2026-12-30 | 吸收分析员 A `docs/analysis-a/review-notes.md`（D-P1-3/4 等）与评审员 0545 原文核实：①0545 修复版本 `>=9.0.0`、影响 AES 读取路径（aes-crypto）已填实；②0548 行补 opt-in 要求 `enforce_header_consistency(true)`、日期 10-17、别名 CVE-2026-115905；③`rars` 依赖必须 `default-features=false` 且不含 `write`（默认特性含 write）；④RAR 读取是替代硬门槛：rars 不过 S-10 时转路径 2（opt-in unrar 独立组件、法务签字），不得静默砍掉；S-10 语料 N≥300 等可测口径；⑤Z-26 证据改仓库相对路径 | A `review-notes.md` @ 4c3a8df；RustSec-0545/0548 原文 |
| v1.4 | 2026-12-30 | 按 B v2.2 一手证据统一 Ziplyn 口径（MIT；v1.1.1 2026-12-26；Win/macOS/Linux 发布物，未本机实测；Rust+CPUI+ziplark-core；RAR 只读经官方 UnRAR C++/`unrar_sys`）；依据 B crates.io 字段 E38/E49 记 rars 默认特性含 `write, parallel, recovery, encryption, cjk-names`，特性子集改由 S-10 P-0 核实（本机 crates.io/raw 超时，源码未复核）；与 00/04/05 口径一致（D-B-R3-1/2） | `docs/analysis-b/review-notes.md` @7ec8025 §2.5；`docs/design/REVISION.md` §8 |
| v1.2 | 2026-12-30 | 吸收评审员 `review/tech-research-review.md` 与 2026-12-30 更正：①zip 安全下限改 **>=9.0.5**（RUSTSEC-2026-0548），锁 `=9.10.1`，§2.5 表 9 条逐条填修复版本/日期（0369=2026-10-10；0545 仍待核实）；②bzip2 后端最终口径：默认 `bzip2`→`libbz2-rs-sys` 纯 Rust，`bzip2-rs`=C 禁用，标准版/`pure-rust` 档均用纯 Rust bzip2，仅 zstd 为档位差异；③符号链接口径统一为「不创建任何链接条目，全阶段默认拒绝」（§0.3）；④`rars` S-10 增四项门槛（兼容性/许可来源/纯 Rust 验证/法务签署）；⑤补齐 `tar`、`ppmd-rust`、`deflate64`、`zopfli`、`libbz2-rs-sys` 版本与许可；⑥许可表区分包装器许可与底层许可 | 评审员 review/tech-research-review.md（8e0110f）；bzip2 0.6.1 源码 Cargo.toml（2026-12-30 下载核对）；crates.io API（2026-12-30） |

---

*本文件的数字、版本、许可与能力均以 2026-12-29 的访问为准；标注 [待验证] 的项在实测前不得进入验收承诺。*
