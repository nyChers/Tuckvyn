# 04 · 技术选型：CPUI 主方案、依赖矩阵与 C/C++ 边界

- 版本：v1.0（2026-12-30）　状态：设计 v1.0，随主设计评审
- 相关：[tech-research.md](./tech-research.md)（证据与版本明细，v1.3）｜[00-prd.md](./00-prd.md)｜[01-mvp.md](./01-mvp.md)｜[02-architecture.md](./02-architecture.md)｜[03-security-and-formats.md](./03-security-and-formats.md)｜[05-roadmap-and-testing.md](./05-roadmap-and-testing.md)
- 证据标记：**[A]** 一手/已核（访问 2026-12-29，或注明 2026-12-30 复核）；**[B]** 仓库自述/二级核验，未独立复现；**[推断]** 判断；**[待验证]** 未实测，进 05 §2 Spike。
- 本文只做**选型决策**与**边界**；格式能力矩阵与安全规则以 [03-security-and-formats.md](./03-security-and-formats.md) 为准，验收以 [01-mvp.md](./01-mvp.md) §4 为准。

---

## 0. 选型结论（一页）

| 层 | 选择 | 锁定 | 理由（证据见 tech-research） |
|---|---|---|---|
| 语言/工具链 | Rust，**MSRV 1.93**（CI 固定 1.93.x 与 stable 两档） | `rust-version = "1.93"` | `sevenz-rust2` 0.30.0 要求 1.93[A]；高于其余依赖（zip 1.89、CPUI 1.89、lzma-rust2 1.85、lz4_flex 1.81、zstd 1.64、bzip2 1.82） |
| GUI | **CPUI `=0.4.3`**（`cpui`，`cpui-desktop` 可选），**仅 UI 壳使用** | `=0.4.3`（0.4.x patch 可评估） | 唯一已验证同类形态（Ziplyn 用 CPUI 做压缩管理器）的纯 CPU Rust 原生 GUI 框架；控件覆盖任务所列需求；Apache-2.0 |
| 应用编排 | 自研 `archive-app`（任务模型/命令/事件/视图模型） | — | UI 与引擎解耦；CPUI 退路成本限制在 `desktop-cpui`（02 §2） |
| 引擎 | 自研 `archive-core` / `archive-format` / `archive-security` / `archive-platform` | — | 统一安全管道；不依赖任何格式 crate 的公开类型（02 §2） |
| ZIP | `zip =9.10.1`（`default-features=false` + 显式特性） | `=9.10.1` | 安全下限 ≥9.0.5（0548）；不用 `extract()` 落盘 |
| DEFLATE/gzip | `flate2` 1.2.0，默认 `miniz_oxide`（纯 Rust） | `^1.2` | 纯 Rust 默认；不启用 `zlib`/`zlib-ng`（C） |
| XZ/LZMA | `lzma-rust2` 0.27.0（纯 Rust） | `^0.27` | 活跃，同作者；替代停更的 `lzma-rs`/`xz2` |
| LZ4 | `lz4_flex` 1.0.1（纯 Rust），P1 读 | `^1.0` | 纯 Rust；不选 C 的 `lz4` |
| Zstd | `zstd` 0.14.6（默认 C `zstd-sys`）；`pure-rust` 档见 §3 | `^0.14` | 标准版唯一 C 后端；纯 Rust 路径待 S-8 |
| bzip2 | `bzip2` 0.6.1 默认后端 `libbz2-rs-sys`（纯 Rust，许可 bzip2-1.0.6） | `^0.6` | **默认即纯 Rust**；禁用 `bzip2-rs`/`bzip2-sys` |
| TAR | `tar` 0.4.47（纯 Rust） | `^0.4` | 只用 header/entry 解析，落盘走自研管道 |
| 7z | `sevenz-rust2` 0.30.0（纯 Rust，Apache-2.0） | `^0.30` | 唯一默认 7z 读写实现；MSRV 1.93；不默认 7-Zip C++ |
| RAR 读（默认候选，P1） | `rars` 0.13.6（Apache-2.0，自述纯 Rust），**`default-features = false`（关闭 `write`）** | 仅过 S-10 四门槛后 | 四门槛见 03 §2.2；未过转路径 2 |
| RAR 读（路径 2，opt-in） | `unrar` 0.5.8（包装 MIT/Apache + 内嵌 UnRAR C++ restriction），独立 feature `format-rar-unrar` | 不进默认分发 | 需法务签字、随附 restriction 文本、README 与源码注释声明 |
| RAR 写 | 不进入产品范围 | — | 成熟度 + 专有算法/法务 |
| 安全/平台 | 自研 `archive-security` + `archive-platform`；`zeroize`、`secrecy`、`getrandom`（版本见 [Cargo 草案](#附录-a依赖草案-不构建)） | — | 无 CPUI、无格式库类型 |
| 打包 | `cargo-packager` 2.x + NSIS（Win）、dmg（macOS）、deb/AppImage（Linux）；签名/公证见 §6 | 待 M0 验证 | CPUI 仅提供打包指引 |

**一句话**：纯 Rust 优先不是口号，而是**默认构建中除 zstd 的 C 后端（BSD-3-Clause）外全部纯 Rust**；所有 C++/受限许可后端（7-Zip C++、unrar、bzip2 C）均为 opt-in 且不进默认分发。

---

## 1. GUI 选型：CPUI 主方案与退路条件

### 1.1 CPUI 事实基线（访问 2026-12-29；详见 tech-research §1）

- **项目**：`https://cpui.io`、`https://github.com/DEEIX-AI/cpui`；crates.io `cpui` 0.4.3（2026-12-21）[A]；许可 **Apache-2.0**[A]；Rust 原生、**纯 CPU 立即模式**自绘 GUI（不依赖 webview/GPU）；仓库约 870 stars、34 个 workspace crate、9 个 locale（含 zh-CN）[B]。
- **平台**：官方声明 Windows 10、macOS 13、Linux glibc 2.28 均 "Verified"；CI 三平台构建[B]；独立 installer/updater 不自带（只提供打包指引：cargo-packager / NSIS / dmg / deb / AppImage）[B]。**不是** Tauri 式 webview，也**不是**系统原生控件；中文 IME、输入法候选窗、高分屏、macOS 10.15、Linux 旧发行版未实测 → **S-1/S-2/S-6**。
- **能力核查（对我们必需）**：Table/VirtualList（行虚拟化 API）、Tree、多选、排序、右键 Context Menu、拖入 Drop、**文件拖出 DragOut**、原生文件对话框、剪贴板、i18n、AccessKit（无障碍树）在 API/示例中存在[A/B]；但 **100k 行滚动性能、拖出到 Explorer/Finder/文件管理器、原生对话框在各平台的表现、中文 IME、无障碍实际可读性** 全部未实测 → K-1..K-7（§1.4）。
- **已知限制/风险**：(1) 项目仅约 1 个月大（0.x），API 可能破坏性变更；(2) 单一组织维护；(3) 文档与示例密度低于 egui/Tauri；(4) 非原生控件，系统观感/平台细节需适配；(5) **Ziplyn 自身仅发布 Windows 构建**，不能作为 macOS/Linux 可用的证据；(6) 拖出/对话框/菜单集成等桌面能力依赖 `cpui-desktop`，成熟度待 Spike；(7) 许可 Apache-2.0 要求保留 LICENSE/NOTICE（如有）与版权声明；不借用 "CPUI" 商标做背书（见 §7）。
- **为什么仍选 CPUI**：用户明确优先 Rust+CPUI；Ziplyn 证明同类产品形态可行；控件面覆盖压缩管理器所需；纯 CPU 自绘带来小包体/低内存潜力[B]；与 Rust 类型系统一体化，无 JS 桥。

### 1.2 对比：为什么暂不优先其他方案

| 方案 | 版本（2026-12-29） | 许可 | 形态 | 不优先的理由 | 作为退路的成本（估，[推断]） |
|---|---|---|---|---|---|
| **CPUI** | 0.4.3 | Apache-2.0 | 纯 CPU 立即模式、Rust 原生 | **主选**（§1.1） | — |
| egui | 0.38.1 | MIT OR Apache-2.0 | 立即模式，GPU（eframe/wgpu/glow） | 成熟度最高，但不是纯 CPU；原生控件/无障碍/拖出要额外 crate（rfd/egui_extras/egui_dnd 等）；与用户"CPUI 优先"不符 | **第一退路**：立即模式心智相近，重写 `desktop-*` 视图层；2–4 人周（待迁移 Spike 校准） |
| Iced | 0.14.0 | MIT | 保留模式，Elm 架构 | 架构更重，控件生态较小；原生 AccessKit 集成是优点 | **第二退路**：视图+消息模型重写；4–6 人周 |
| Tauri | 3.0.0-alpha.7（主线仍 alpha；稳定线 2.x） | Apache-2.0 OR MIT | Web 前端 + Rust 后端 | 系统 WebView 差异、需 JS/HTML 栈、内存/体积通常更高；仅"必须 Web UI"时选 2.x | 6–10 人周 |
| Slint | 1.19.1 | 本次未核（公开信息为 GPLv3/商业/免版税多许可，[待验证]） | 声明式 DSL + 代码生成 | 引入 DSL/代码生成与许可评估；不优先 | — |
| 原生包装（Win32/Cocoa/GTK） | — | — | 每平台一套 | 三平台三套 UI，成本最高 | — |

> 结论：CPUI 主选；egui 第一退路（同为立即模式、社区成熟）；Iced 第二；Tauri 仅当"必须 Web UI"。

### 1.3 决策表：CPUI 主选、锁定 0.4.x、退路触发（与 tech-research §1.7 一致）

**默认决策（生效）**：UI 壳采用 **CPUI `=0.4.3`**（crates.io 锁定，不用 git/path 依赖）；`archive-*` 核心与 `desktop-cpui` 物理隔离（02 §2）；每个里程碑做一次升级窗口评估（仅 0.4.x patch；0.5 需迁移评估）。**P0 开工即锁 0.4.x——只要 M0 Sprint 0 的 S-1..S-6 全部通过就锁定当前 0.4.x patch，不等待 30 天观察期**；若未通过，按下表触发退路评估。锁定不等于永不升级；每里程碑一次评估、每次升级跑同一套 UI 冒烟与性能用例。

| 编号 | 触发条件（任一命中即启动退路评估） | 观察方式/时限 | 退路动作 |
|---|---|---|---|
| T1 | 任一目标平台无法构建/稳定启动，或中文 IME、文本渲染、高分屏存在阻塞缺陷，且发布版/主干 **30 天未修复**或连续 2 个 minor 未解决 | S-1/S-2/S-6；CI 三平台 | 冻结 CPUI 版本，切第一退路 egui |
| T2 | 关键能力缺口无法在应用层补齐：拖入/拖出、文件对话框、右键菜单、100k 行 Table 性能不达标，或 CPUI 无对应能力且无法用低风险方式补齐 | S-1/S-3/S-4/S-5（**文件拖出/拖放/原生目录对话框为必须通过的 Spike**） | 同上 |
| T3 | 版本升级破坏性变更 ≤2 人周内无法迁移，或每 2 个 minor 必破坏我们使用的公共 API | 升级评估记录 | 冻结旧版或切退路，登记技术债 |
| T4 | 维护中断：仓库 30 天无提交、release 断供、许可变更或安全事件未响应 | 每月巡检 | 冻结当前版本，启动 egui 迁移评估 |
| T5 | 无障碍（Table/Tree 可读、键盘可达）在 CPUI 下无法通过验收 | S-6 + 评审 | 评估补丁/自研适配；仍不行切 Iced（原生 AccessKit）或 Tauri |

**迁移成本可控的前提（硬约束）**：CPUI 类型只出现在 `desktop-cpui`；`archive-app` 对外暴露命令/事件/视图模型（纯 Rust 类型），不暴露 `cpui::Ui`（02 §2.1、§5）。退路顺序：**egui（2–4 人周）→ Iced（4–6 人周）→ Tauri 2.x 稳定线（6–10 人周）**；成本为 [推断]，由 M0 迁移 Spike（半天，抽 3 个视图做 egui 原型）校准。

### 1.4 CPUI 风险与必须验证的 Spike（K 系列，映射 05 §2）

| ID | 待验证项 | Spike 判据（通过条件） | 不过的后果 |
|---|---|---|---|
> **Spike 编号映射（04 的 K 系列 → 05 §2 的 S 系列）**：K-1 → S-1/S-13（三平台打包/签名）；K-2 → S-1/S-2（大列表/高 DPI/CJK/Table/多选）；K-3 → S-3（拖入/原生对话框）；K-4 → S-4（文件拖出）；K-5 → S-1/S-2（IME/剪贴板/更新速率）；K-6 → S-6（无障碍）；K-7 → 升级评估（并入 S-1 回归）。退路触发中的 S 编号一律以 05 §2 为准。

| K-1 | 三平台构建/启动与打包 | Win10/11、macOS 13+（arm64/x64）、Linux glibc 2.28（deb/AppImage）各产出可启动安装包；首启 ≤1s（目标，S-1 校准） | T1 退路 |
| K-2 | 100k 行虚拟 Table 滚动/排序/多选 | 100k 行数据加载后稳定 ≥55 FPS（目标，参考机定义见 05 §4.3），内存预算见 02 §7；无逐帧卡顿 | T2；必要时应用层分页/虚拟化 |
| K-3 | 原生文件对话框（Win/macOS/Linux）、右键菜单 | 打开/保存/选择目录在目标桌面环境可用；菜单可键盘操作 | T2；退路或应用层补丁 |
| K-4 | **拖入与文件拖出** | 从 Explorer/Finder/Nautilus 拖入多文件触发；**从归档条目拖出到文件管理器（VirtualFile/LocalFile 语义）在 Win/macOS/Linux 可落地**；拖出限制（仅本地临时文件 vs 虚拟文件）记录在案 | T2；若拖出不可行，P1 拖出改为"解压到临时目录 + 打开"并如实标注 |
| K-5 | 中文 IME、字体/缩放、高分屏 | 中文拼音输入可用；125%–200% 缩放下布局不破；CJK 文件名渲染正确 | T1 |
| K-6 | 无障碍（AccessKit）键盘/读屏 | 关键操作键盘可达；AccessKit 树可被平台读屏读出任务状态/列表 | T5 |
| K-7 | 升级兼容 | 0.4.x 内 patch 升级不改我们使用的 API；记录 changelog 评估 | T3 |

> K-4 特别说明：**文件拖出（DragOut）是 P1 承诺的前置，必须在 M0 末前由 Spike 给出结论**；若 CPUI 的拖出在某个平台只能"拖出本地临时文件"，则该平台采用"先解压到私有临时目录再拖出并在退出时清理"的降级实现，产品文案不得承诺"虚拟文件拖出"。

> 性能口径注：**多线程解压不在 P0**；P0 解压/压缩为单任务单 worker 串行条目流，多任务并发由任务池提供；单归档内多线程解压（固实块/分片并行）列 P1/P2 性能评估，目标值见 00 §4 与 05 §2 S-12。

---

## 2. 纯 Rust 优先：分层与边界

| 档 | 内容 | 后端 | 默认分发 | 状态 |
|---|---|---|---|---|
| L0 纯 Rust 默认 | `zip`、`flate2`(miniz_oxide)、`lzma-rust2`、`lz4_flex`、`bzip2`→`libbz2-rs-sys`、`tar`、`sevenz-rust2`、`ppmd-rust`、`deflate64`、`zopfli` | 纯 Rust | ✅ | 已核 |
| L1 宽松 C，仅标准版 | `zstd`→`zstd-sys`（BSD-3-Clause，随源码静态编译） | C | ✅ 标准版 | 已核 |
| L2 opt-in C/C++ / 受限 | `unrar`（路径 2，独立组件）；7-Zip C++（仅 S-9 触发后，可选外部后端） | C++ | ❌ 不进默认 | 需法务 |
| L3 不选/停更 | `lzma-rs`、`xz2`、`sevenz-rust` 0.6.1、C 的 `lz4`、`unar`（crates.io，非 RAR）、`liblzma`（仅作兼容性备选不默认） | — | ❌ | 已核 |

**两档构建（冻结口径，写入 01 AC-P-01 与 CI）**：

- **标准版（默认）**：`zip` 特性 = `aes-crypto, bzip2, deflate, deflate64, lzma, ppmd, xz, time, zstd`（`default-features = false`）；`flate2` 默认 `miniz_oxide`；`bzip2` 默认（**纯 Rust `libbz2-rs-sys`**）；`zstd` 默认（C `zstd-sys`）。**禁 `bzip2-rs`、`bzip2-sys`、`legacy-zip`、`zopfli`（P0 不开最高档）**。
- **`pure-rust` 档**：`zip` 特性 = `aes-crypto, bzip2, deflate, deflate64, lzma, ppmd, xz, time`（**仅关闭/替换 zstd**）；若 S-8 证实 `zstd-rs` 特性可用则加 `zstd-rs`，否则不含 `.zst`/ZIP-ZSTD 能力（GUI 显示"本构建不支持"，不静默失败）。
- **两档都不含**：`bzip2-rs`（C）、`bzip2-sys`、`legacy-zip`、`unrar`、7-Zip C++、`lzma-rs`、`xz2`。
- CI 用 `cargo tree -e features` 对两档做白名单断言（01 AC-P-01）；标准版唯一 C 后端 `zstd-sys`。

**为何 bzip2 需特别说明（评议 D-P1-1）**：`bzip2` crate 0.6.1 的 `default = ["dep:libbz2-rs-sys"]`（纯 Rust 重实现，许可字段 `bzip2-1.0.6`）[A]；`zip` 的 `bzip2` 特性 → `bzip2/default` → `libbz2-rs-sys`；命名为 `bzip2-rs` 的 `zip` 特性反而启用 `bzip2/bzip2-sys`（C）。**这是命名陷阱**：标准版与 `pure-rust` 档都用 `zip` 的 `bzip2` 特性（纯 Rust），绝不启用 `bzip2-rs`。`libbz2-rs-sys` 虽为纯 Rust，但许可为 `bzip2-1.0.6`（非 MIT/Apache）：**须法务确认条文、随包附文本与署名、写入 NOTICE（S-11）**。

---

## 3. 压缩库矩阵：决定、禁用与风险

（版本/许可/维护的完整证据见 tech-research §2.1；下表是决策摘要，访问 2026-12-29，2026-12-30 复核 bzip2/zip 源码。）

| 领域 | 采用 | 版本 | 许可 | 纯 Rust | 关键决定/备注 |
|---|---|---|---|---|---|
| ZIP 容器 | `zip` | **9.10.1** | MIT | 主逻辑纯 Rust | `default-features=false`+显式特性；**禁用 `extract()` 系列**；`ZipStreamReader`/`ZipReadOptions::enforce_header_consistency(true)`（0548）；AES 认证码校验（0545）+ 提前 EOF/空 AES 不提交明文；ZIPX/不支持的压缩方法明确报错（无静默回退） |
| DEFLATE/gzip | `flate2` | 1.2.0 | MIT OR Apache-2.0 | 默认 `miniz_oxide` 纯 Rust | 不启用 C 的 `zlib`/`zlib-ng` |
| XZ/LZMA | `lzma-rust2` | 0.27.0 | Apache-2.0 | ✅ | 替代停更 `lzma-rs`/`xz2`；7z 的 LZMA/LZMA2 共用此实现（经 sevenz-rust2） |
| LZMA 兼容备选 | `liblzma` | 0.4.9 | MIT OR Apache-2.0 | ❌ C 绑定 | 不默认；仅 S-8 兼容性备选 |
| Zstd | `zstd` | 0.14.6 | BSD-3-Clause | 默认 C（`zstd-sys` 8.5.0） | 标准版唯一 C；`pure-rust` 档待 S-8（`rust-backend` 或独立 `zstd-rs` 0.1.0，早期） |
| bzip2 | `bzip2` | 0.6.1 | MIT OR Apache-2.0（crate）；`libbz2-rs-sys` 0.2.8 为 bzip2-1.0.6 | 默认纯 Rust | 禁用 `bzip2-rs`/`bzip2-sys`；许可文本法务确认 + NOTICE |
| LZ4 | `lz4_flex` | 1.0.1 | MIT | ✅ | P1 读（tar.lz4/单流 .lz4）；7z LZ4 仅 S-9 验证后 P1 |
| TAR | `tar` | 0.4.47 | MIT OR Apache-2.0 | ✅ | 只用解析；落盘自研 |
| 7z | `sevenz-rust2` | **0.30.0** | Apache-2.0 | ✅ | MSRV 1.93；唯一默认读写；见 §4 |
| PPMd | `ppmd-rust` | 1.6.0 | CC0-1.0 OR MIT-0 | ✅ | 随 `zip` `ppmd`；保留署名 |
| Deflate64 解压 | `deflate64` | 0.1.12 | MIT | ✅ | 随 `zip` `deflate64`；不开放写 |
| zopfli | `zopfli` | 0.8.4 | Apache-2.0 | ✅ | P0 不开最高档；P2 可选 |
| RAR 读 | `rars` | 0.13.6 | Apache-2.0（法务核对中） | 自述纯 Rust（待证） | **`default-features=false`**（默认含 `write`）；过 S-10 四门槛才进 P1 默认；见 §5 |
| RAR 读（opt-in） | `unrar` | 0.5.8 | 包装 MIT OR Apache-2.0；内嵌 UnRAR restriction | ❌ C++ | 不进默认分发；见 §5 |
| 已停更/不选 | `sevenz-rust` 0.6.1、`lzma-rs` 0.3.0、`xz2` 0.1.7、`lz4`（C）、`unar` 0.1.2、`liblzma` 默认 | — | — | — | 见 tech-research §2.1 |

**ZIP 安全基线（必须写进 `Cargo.toml` 与 CI）**：`zip =9.10.1`（`>=9.0.5` 是 0548 最严下限；锁定最新 patch）；**产品代码禁止调用** `ZipArchive::extract`、`extract_file`、`extract_unwrapped`、`ZipStreamReader::extract` 等直接落盘 API（CI `grep`/clippy 规则 + 代码评审）；只读 entry 流并写入自研安全管道（03 §3.5）。`zip` 相关 9 条 RustSec 公告（2025 年 1 条 0168 + 2026 年 8 条 0367/0368/0369/0429/0545/0546/0547/0548）见 tech-research §2.5；`cargo-audit`/`cargo-deny` 进 CI，目标**零未修复 high/critical**。

**Ziplyn 同名消歧（评议提醒）**：设计文档中 "Ziplyn" 指参考产品 `Astral-Yang/ziplyn`（Rust+CPUI+7z FFI，GPL-3.0，v1.0.0-rc.2，仅 Windows 构建[B]）；**不是**任何名为 `zip`/`zip-rs`/`ziplyn` 的依赖。本设计**不依赖、不拷贝 Ziplyn 代码**（仅作为 CPUI 能力与交互的旁证）；若未来参考其实现，注意 GPL-3.0 传染性，不得混入 Apache/MIT 代码树。同理 `ziplark` 仅作产品参考。

---

## 4. 7z 写入策略：`sevenz-rust2` 唯一默认

（完整对比见 tech-research §2.6；格式分期见 03 §2.1。）

| 方案 | 许可/构建 | 能力 | 决定 |
|---|---|---|---|
| **A. `sevenz-rust2` 0.30.0** | Apache-2.0；纯 Rust；MSRV 1.93；单一维护者 | LZMA/LZMA2/BZIP2/PPMd/DEFLATE/LZ4/ZSTD（feature）、BCJ 过滤器、AES-256、固实、`compress_to_path_encrypted`；多卷/加密头/恢复记录未证实 | **默认且唯一默认 7z 写入实现**；P0 开放 LZMA2 + 可选 AES-256 + 固实缺省；S-9 验证互通 |
| B. 自研 7z 容器 | 工作量最大 | — | 不选；只做上游贡献/fork 兜底 |
| C. 封装 7-Zip C++（`7z.dll`/源码） | LGPL-2.1+（含 unRAR restriction 片段）；静态/修改有重链接义务；C++ 构建 | 完整 | **不默认**；仅 S-9 触发条件满足后作为 **opt-in 外部后端**（动态加载或独立 helper 进程），不进默认分发 |
| D. 用户自装 7z CLI | 依赖用户 | 完整 | P2 疑难包重试选项，非默认 |

- **触发 C 的条件**：S-9 显示 `sevenz-rust2` 在 P0 必需场景（7-Zip 26.06 与 Bandizip 8.03 生成的 LZMA2/AES 单卷包）**互通失败率 > 0**，或出现不可接受的数据损坏/性能差距，且上游 30 天内无修复路径。做法：动态库/独立进程封装，源码与 license 随包，默认构建不启用，法务确认 LGPL 合规（提供源码获取方式）。若 S-9 仅证明 **AES-256 写入** 或 **固实写入** 不满足 P0：**优先收窄 P0 承诺**（该能力降 P1/已知限制），**不因此引入 C++**，除非同时满足触发条件。
- **`sevenz-rust` 0.6.1 禁止选用**（维护者声明停止维护）；`lzma-rs`/`xz2` 同属停更。
- **MSRV 策略**：全仓 `rust-version = "1.93"`；CI 固定 1.93.x + stable；`sevenz-rust2` 若未来升级要求更高 MSRV → 单独评估（可接受则升级，否则降级该 crate 并重新评审）；其余依赖的 MSRV 均 ≤1.93[A]。不为兼容旧工具链而放弃 `sevenz-rust2`。

---

## 5. RAR 策略与许可边界（评议硬门槛）

| 路径 | 组件 | 许可（包装 vs 底层） | 分发 | 触发/条件 |
|---|---|---|---|---|
| 路径 1（默认候选，P1） | `rars` 0.13.6，**`default-features=false`**（不含 `write`） | crate Apache-2.0；**仓库 LICENSE 文本与贡献者来源须法务核对** | 仅当 S-10 四门槛通过后进 P1 默认构建 | 见下 |
| 路径 2（opt-in） | `unrar` 0.5.8 + 内嵌 UnRAR C++；独立 feature/crate `format-rar-unrar` | 包装 MIT OR Apache-2.0；**底层 UnRAR restriction**（非 OSI 自由许可；不得用于重建 RAR 压缩算法；分发须在文档与源码注释声明） | **默认分发不含**（定义见本表下方）；可经用户显式勾选安装（若随安装器提供：默认不勾选、须法务签字、独立 UnRAR 许可/restriction 文本与 SBOM 分项）或作独立可选组件下载；CI 断言默认安装包/SBOM 不含 `unrar`/`libunrar` | 路径 1 未过时启用；需法务签字、随附 UnRAR 许可文本与 restriction、README/源码注释声明；法务否决路径 2 → 回产品层重议"替代 Bandizip"目标 |
| RAR 写入 | — | — | 不做 | 不进入 P0/P1/P2（成熟度 + 专有算法/法务） |

> **"默认分发"唯一定义（五处一致）**：默认分发 = **默认构建二进制 + 默认安装流程**（默认不安装任何 UnRAR 派生组件）。路径 2 组件若随安装器提供，必须**默认不勾选、用户显式选择**、独立 UnRAR 许可/restriction 文本与 SBOM 分项，且 CI 校验默认产物与默认安装包/SBOM 不含 `unrar`/`libunrar`；不随默认安装包提供亦可。**路径 1 未过时不得静默砍掉 RAR**：转路径 2，或法务否决路径 2 时回到产品层重议"替代 Bandizip"目标。

**S-10 四门槛（任一未过 → 路径 1 不进默认；转路径 2，或法务否决路径 2 时回到产品层重议"替代 Bandizip"目标，不得静默砍掉 RAR 读取）**：
1. **兼容性**：RAR3/4/5/7、固实、加密、分卷、损坏包；与 WinRAR 7.30 / UnRAR 对照，语料 N≥300，**正确率 ≥99% 且零静默错误/无 panic**（判据细节见 05 §2 S-10）。
2. **许可/来源**：crate LICENSE 与仓库 LICENSE 文本一致；依赖树无 UnRAR 派生件；`default-features=false` 不含 `write`。
3. **纯 Rust 声明**：`cargo tree` 无 C/C++ 构建依赖，可复现构建；**通过前不得称"纯 Rust RAR 读取"**。
4. **法务**：RAR 专有算法与独立实现可分发性的书面意见；通过后随包附 `rars` 许可与声明。

**许可 ≠ 包装器许可（评议硬门槛，务必区分）**：

| 组件 | 包装层许可 | 底层/实际许可 | 分发义务（默认还是 opt-in） |
|---|---|---|---|
| `rars` | Apache-2.0 | 同 crate（待法务核对仓库 LICENSE） | 若进默认：保留 LICENSE/版权声明；NOTICE（如有） |
| `unrar` | MIT OR Apache-2.0 | **UnRAR restriction**（RARLAB） | **默认不含**；opt-in 时随附 restriction 文本、文档与源码注释声明、不用于重建 RAR 压缩算法；法务签字 |
| 7-Zip C++ | LGPL-2.1+（部分 "LGPL with unRAR restriction"） | 同上 + unRAR 片段 | **默认不含**；opt-in 时 LGPL 合规（源码/重链接方式）+ unRAR restriction；法务确认 |
| `bzip2`→`libbz2-rs-sys` | MIT OR Apache-2.0 | **bzip2-1.0.6** | 默认含；随包附 bzip2-1.0.6 文本与署名 + NOTICE + 法务确认 |
| `zstd`→`zstd-sys` | BSD-3-Clause | BSD-3-Clause（C zstd 源码） | 默认含（标准版）；随包附 BSD-3 文本与 NOTICE |
| `zip` 的 `bzip2-rs` 特性 | — | 触发 `bzip2-sys`（C，bzip2 许可） | **禁用**；两档都不启用 |
| `zip` 的 `bzip2` 特性 | — | `bzip2/default`→`libbz2-rs-sys`（纯 Rust，bzip2-1.0.6） | 默认含；同上 NOTICE/文本 |

**UnRAR restriction 的隔离（评议硬门槛）**：7-Zip、NanaZip、ZipLark、Ziplyn 的解压能力均含/依赖 UnRAR 派生代码或官方 UnRAR/libunrar[B]；**我们不能通过"参考它们的功能/代码"间接取得 UnRAR 派生实现**。做法：默认构建不含任何 UnRAR 派生代码；若路径 2 启用 `unrar`，它只存在于独立 crate/feature 与安装器可选组件中，构建产物与许可声明分离，法务确认；**不把 7-Zip C++ 或 ZipLynk/ZipLark 的 RAR 相关代码拷入本仓库**。NanaZip 的 MIT+CC BY-ND 资源许可也不允许复制其图标/资源。

---

## 6. 打包、签名与分发（跨平台）

| 平台 | 产物 | 工具 | 必需 | 待验证 |
|---|---|---|---|---|
| Windows 10/11 | NSIS 安装包（`.exe`）+ 便携 zip | `cargo-packager` 2.x + NSIS | Authenticode 代码签名（EV/OV，证书与 SmartScreen 信誉）；ARM64 交叉编译 | S-13：签名、SmartScreen 时间、ARM64 构建、Windows 11 右键（Sparse MSIX，P1） |
| macOS 13+ | `.dmg`/`.app`（arm64 + x64 或 universal） | cargo-packager + codesign/notarytool | Developer ID 签名 + 公证（ hardened runtime） | S-13：公证/分发、universal 构建、拖出到 Finder（K-4） |
| Linux | `.deb` + AppImage（glibc ≤2.28 基线） | cargo-packager | 依赖 `libgtk`? CPUI 纯 CPU 但文件对话框/系统集成可能依赖 X11/Wayland 库**待验证**；AppImage 打包 | S-13：glibc 2.28 旧发行版构建、Wayland/X11、桌面文件关联（P1） |

- CPUI 自身只提供打包指引[B]；安装器/更新器/自动更新（P2）由我们自建；更新需 HTTPS + 签名校验（05 §2 风险）。
- 发布物：标准版（默认，含 C zstd）与 `pure-rust` 档（可选，Linux musl 候选，S-8 后定）；"关于"页展示各档能力差异（03 §2.3）。
- 构建可复现：锁 `Cargo.lock`、固定工具链、SBOM（`cargo-cyclonedx` 或 `cargo-sbom`）、第三方许可清单（`cargo-about`）；CI 产出 `licenses.html`/`NOTICE`。

---

## 7. 许可合规与供应链

**依赖引入规则（冻结）**：
1. 新增依赖须在 PR 说明用途、维护状态、许可、纯 Rust/C 状态；默认构建新增 C/C++ 依赖需架构评审；GPL/AGPL/UnRAR restriction 派生代码**不进默认构建**。
2. 版本在 `Cargo.toml` 用精确或 `~` 锁关键安全依赖（`zip =9.10.1`、`sevenz-rust2 ^0.30`、`bzip2 ^0.6`、`zstd ^0.14`、`lzma-rust2 ^0.27`、`cpui =0.4.3`），`Cargo.lock` 入库。
3. 每月一次 `cargo-audit` + `cargo-deny`（advisories/bans/licenses）；high/critical 未修复 → 阻断发布，评估降级/替换（05 风险 R-9）。
4. `cargo tree -e features` 断言两档构建（01 AC-P-01）；`cargo tree -i unrar` 必须为空（默认）。
5. SBOM（CycloneDX JSON）随每个 release 发布；第三方许可清单 + NOTICE 随安装包与应用内"关于"页。
6. 淘汰清单：`sevenz-rust` 0.6.1、`lzma-rs`、`xz2`、crates.io `unar`、`legacy-zip`、`bzip2-rs`、`bzip2-sys`、`lz4`（C）、默认 `liblzma`。

**CPUI 许可（Apache-2.0）**：分发时保留 LICENSE 与版权声明，若上游存在 NOTICE 文件则随附其内容；修改 CPUI 源码（若打补丁）需标注修改；**不得使用 CPUI 名称/logo 暗示背书**（商标，待品牌确认；产品名 Kestrel 需商标检索）。

**Ziplyn/ZipLark 参考边界**：只读它们的公开 README/许可/交互；**不复制代码**（Ziplyn GPL-3.0；ZipLark 许可与 UnRAR 派生需按其仓库核实[B]）。本设计不依赖它们作为运行时组件。

---

## 8. 关键假设与 Spike 映射（汇总；详见 05 §2）

| 假设/风险 | 证据 | 验证（Spike） | 未过的后果 |
|---|---|---|---|
| CPUI 0.4.3 三平台可交付、控件满足 | 官方平台声明/API[A/B]；Ziplyn 同类但仅 Windows[B] | S-1..S-6 / K-1..K-7（M0） | 退路 egui（§1.3） |
| CPUI 文件拖出/拖放/原生对话框可用 | API 存在[A/B]，未实测 | K-3/K-4（M0，**必须**） | 拖出降级实现或退路 |
| `sevenz-rust2` 0.30 与 7-Zip 26.06/Bandizip 8.03 互读 | README[A]；未实测 | S-9（M0） | 7z 写入/高级能力降 P1、已知限制；触发 C++ 条件才引入外部后端 |
| `rars` 0.13.6 可作 P1 默认 RAR（含许可/来源） | README/crates[A/B]；四门槛 | S-10（M1 前） | 转路径 2 opt-in `unrar` |
| 纯 Rust 后端性能达标（bzip2/lzma/lz4） | 未实测 | S-8/S-12 | `pure-rust` 档仅关闭 zstd；性能不达标可换宽松 C 后端但保持标准版纯 Rust 优先 |
| 默认构建仅 C zstd；两档可构建 | `cargo tree` 源码核对[A]；实际构建未做 | S-11（M0） | 关闭 zstd 或调整纯 Rust 档定义；记录例外 |
| 打包/签名/公证三平台可行 | cargo-packager 文档[B] | S-13（M0–M3） | 改用各平台原生打包脚本，不阻塞架构 |
| 用户愿迁移/可替代 Bandizip | 弱证据 | H1 用户研究（立项前） | 产品定位/定价重议（不进架构） |

---

## 附录 A：依赖草案（不构建；版本以 2026-12-29 核查为准）

```
[workspace]  resolver = "2"   rust-version = "1.93"
# UI 壳
cpui = "=0.4.3"                 # Apache-2.0；仅 desktop-cpui 依赖
cpui-desktop = "=0.4.3"         # 可选：原生对话框/拖出/菜单（按 K-3/K-4 结论）
# 容器/编解码
zip = { version = "=9.10.1", default-features = false, features = [
  "aes-crypto","bzip2","deflate","deflate64","lzma","ppmd","xz","time","zstd"] }  # 标准版；pure-rust 去掉 zstd（或 S-8 后 zstd-rs）
flate2 = { version = "1.2.0", default-features = false, features = ["rust_backend"] }
lzma-rust2 = "0.27.0"
lz4_flex = "1.0.1"              # P1 读；也可作为 zip 之外的独立依赖
zstd = { version = "0.14.6", default-features = false } # 默认 C；pure-rust 档不启用
bzip2 = "0.6.1"                                  # 默认特性 dep:libbz2-rs-sys（纯 Rust）；禁止 bzip2-sys / bzip2-rs
tar = "0.4.47"
sevenz-rust2 = { version = "0.30.0", features = ["aes256","bzip2","ppmd","compress","util"] } # 以 0.30 实际特性名为准（S-9 核实）
# RAR（P1；必须过 S-10 才加入默认）
rars = { version = "0.13.6", default-features = false, optional = true }  # 不含 write
unrar = { version = "0.5.8", optional = true }   # 仅 feature = "format-rar-unrar"；不进默认
# 安全/平台/工具
zeroize = "1"
secrecy = "0.10"                # 版本待核
getrandom = "0.4"               # 版本待核
tracing = "0.1"
thiserror = "2"
```

> 注：`bzip2` 的 `default-features = false` 会**关闭** `libbz2-rs-sys` 默认后端；正确写法是 `bzip2 = "0.6.1"`（默认启用 `libbz2-rs-sys`）或显式 `features = ["libbz2-rs-sys"]`（以 crate 实际特性名为准）。**禁止** `features = ["bzip2-sys"]` 或 `zip` 的 `"bzip2-rs"`。依赖草案在 S-8/S-11 时以 `cargo tree -e features` 实测后固化到 `Cargo.toml`（不在本阶段写实现代码）。`secrecy`/`getrandom`/`cpui-desktop` 版本须在 M0 锁定并与 `Cargo.lock` 一致；表内未标精确版本的以 crates.io 最新稳定为准，新增即评审。
>
> 依赖草案中的特性名（如 `sevenz-rust2` 的 `ppmd`/`compress`/`util`、`zip` 的 `zstd`）需在 M0 按实际 crate 元数据复核；**语义决定（两档边界、禁用清单）不因特性名变化而改变**。

---

## 附录 B：修订记录（本文档）

- v1.0（2026-12-30）：初版。综合 tech-research v1.3；CPUI 主选与 0.4.x 锁定/退路触发；纯 Rust 两档显式特性；bzip2 事实更正（默认 `libbz2-rs-sys` 纯 Rust，`bzip2-rs` 为 C 禁用）；`sevenz-rust2` 0.30 唯一默认 7z 写入与 MSRV 1.93；`rars` 0.13.6 `default-features=false` + S-10 四门槛；包装器许可≠底层许可与 UnRAR 隔离；Ziplyn 同名消歧。待评审。
