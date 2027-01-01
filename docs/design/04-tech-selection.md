# 04 · 技术选型：CPUI 主方案、依赖矩阵与 C/C++ 边界

- 版本：v2.1（2027-01-02，同步 09 codec 核心复用分层）　状态：设计 v2.1（基于 v2.0 rev4 双模式；v2.1 仅调整编解码 crate 分层/feature 归属），随主设计评审
- 相关：[06-dual-mode.md](./06-dual-mode.md)（编解码实现与双模式，**以此为最终口径**）｜[07-feature-plan.md](./07-feature-plan.md)｜[08-ai-delivery-plan.md](./08-ai-delivery-plan.md)｜[tech-research.md](./tech-research.md)｜[09-codec-core-reuse.md](./09-codec-core-reuse.md)｜[00-prd.md](./00-prd.md)｜[01-mvp.md](./01-mvp.md)｜[02-architecture.md](./02-architecture.md)｜[03-security-and-formats.md](./03-security-and-formats.md)｜[05-roadmap-and-testing.md](./05-roadmap-and-testing.md)
- 证据标记：**[A]** 一手/已核（访问 2026-12-29，或注明 2026-12-30 复核）；**[B]** 仓库自述/二级核验，未独立复现；**[推断]** 判断；**[待验证]** 未实测，进 05 §2 Spike。
- 本文只做**选型决策**与**边界**；格式能力矩阵与安全规则以 [03-security-and-formats.md](./03-security-and-formats.md) 为准，验收以 [01-mvp.md](./01-mvp.md) §4 为准。

---

## 0. 选型结论（一页）

| 层 | 选择 | 锁定 | 理由（证据见 tech-research） |
|---|---|---|---|
| 语言/工具链 | Rust，**MSRV 1.93**（CI 固定 1.93.x 与 stable 两档） | `rust-version = "1.93"` | `sevenz-rust2` 0.30.0 要求 1.93[A]；高于其余依赖（zip 1.89、CPUI 1.89、lzma-rust2 1.85、lz4_flex 1.81、zstd 1.64、bzip2 1.82） |
| GUI | **CPUI `=0.4.3`**（`cpui`，`cpui-desktop` 可选），**仅 UI 壳使用** | `=0.4.3`（0.4.x patch 可评估） | 唯一已验证同类形态（Ziplyn 用 CPUI 做压缩管理器）的纯 CPU Rust 原生 GUI 框架；控件覆盖任务所列需求；Apache-2.0 |
| 应用编排 | 自研 `tuckvyn-app`（任务模型/命令/事件/视图模型） | — | UI 与引擎解耦；CPUI 退路成本限制在 `tuckvyn-desktop`（02 §2） |
| 引擎 | 自研 `tuckvyn-core` / `tuckvyn-format` / `tuckvyn-security` / `tuckvyn-platform` | — | 统一安全管道；不依赖任何格式 crate 的公开类型（02 §2） |
| ZIP | `zip =9.10.1`（`default-features=false` + 显式特性） | `=9.10.1` | 安全下限 ≥9.0.5（0548）；不用 `extract()` 落盘 |
| 编解码实现边界 | **`CodecProvider` 端口**（`tuckvyn-codec`）：HP 与 PR 各一套 provider（共享 `tuckvyn-codec-common`），由 `tuckvyn-codec-suite` 按 feature 装配；容器只依赖 API 并由 app 注入（06 §2/§3、09） | 端口 trait 冻结 | 每种编解码可在不触碰容器/安全管道的前提下替换；变体由 suite 的互斥 Cargo feature 决定；核心可被其他项目复用 |
| DEFLATE/gzip | **HP：libdeflate 1.27**（经 `libdeflater` 1.27.1，MIT）；**PR：flate2 1.2.0 + zlib-rs 0.6.10** | `=1.27.1` / `=0.6.10` | 06 §4 实现选择表（目标选择，待 S-COD 认证）；PR 备选 miniz_oxide；HP 不启用 zopfli 最高档（P2 再评估） |
| XZ/LZMA | `lzma-rust2` 0.27.0（两模式；HP 未达门槛时切 `liblzma` 0.4.9，S-COD-3） | `^0.27` | 活跃，同作者；替代停更的 `lzma-rs`/`xz2` |
| LZ4 | `lz4_flex` 1.0.1（PR）；HP 由 S-COD-4 判定是否切 C `lz4` 1.28.1（BSD-2） | `^1.0` / `^1.28` | 读两模式 P0（单流/tar.lz4，v0.3）；06 §4/§5 |
| Zstd | **HP：`zstd` 0.14.6 → zstd C 1.6.0**（BSD-3）；**PR：`ruzstd` 0.9.1 读、写关闭直到 G4**；`libzstd-rs` 0.1 不满足门槛不入表 | `^0.14` / `=0.9.1` | 06 §4/§6：ruzstd 自述慢 1.4–3.5×；PR 读可用、写置灰 |
| Brotli | 两模式 `brotli` 9.1.6；HP 由 S-COD-5 判定是否切 `brotli-sys`（MIT） | `^9` | 容器内 Brotli（zip 方法 12 等）；读 P1 |
| bzip2 | `bzip2` 0.6.1 → `libbz2-rs-sys` 0.2.8（纯 Rust，许可 bzip2-1.0.6）；**两模式相同** | `^0.6` | 默认即纯 Rust；禁用 `bzip2-rs`/`bzip2-sys`；NOTICE/S-11 |
| AES/CRC | RustCrypto `aes`/`ctr`/`cbc`/`hmac`/`sha1`/`sha2`/`pbkdf2` + `crc32fast`（两模式相同；AES-NI 运行时探测） | 视 `cargo tree` 锁定 | 两模式同实现，避免加密路径两套审计面（06 §4） |
| TAR | `tar` 0.4.47（纯 Rust） | `^0.4` | 只用 header/entry 解析，落盘走自研管道 |
| 7z | `sevenz-rust2` 0.30.0（纯 Rust，Apache-2.0） | `^0.30` | 唯一默认 7z 读写实现；MSRV 1.93；不默认 7-Zip C++ |
| RAR 读（默认候选，**P0：v0.2 起**） | `rars` 0.13.6（Apache-2.0，自述纯 Rust），**特性子集待 S-10 前置验证 P-0 核实**（默认含 `write, parallel, recovery, encryption, cjk-names`；不得启用 `write`） | 过 S-10 四门槛后进默认构建 | 四门槛见 03 §2.2；未过转路径 2（opt-in unrar 组件，AC-P-07）；特性冲突见 §5 注 |
| RAR 读（路径 2，opt-in） | `unrar` 0.5.8（包装 MIT/Apache + 内嵌 UnRAR C++ restriction），独立 feature `format-rar-unrar` | 不进默认分发 | 需法务签字、随附 restriction 文本、README 与源码注释声明 |
| RAR 写 | 不进入产品范围 | — | 成熟度 + 专有算法/法务 |
| 安全/平台 | 自研 `tuckvyn-security` + `tuckvyn-platform`；`zeroize`、`secrecy`、`getrandom`（版本见 [Cargo 草案](#附录-a依赖草案-不构建)） | — | 无 CPUI、无格式库类型 |
| 打包 | `cargo-packager` 2.x + NSIS（Win）、dmg（macOS）、deb/AppImage（Linux）；签名/公证见 §6 | 待 v0.1 验证 | CPUI 仅提供打包指引 |

**一句话（v2.0 双模式）**：**默认发布 HP 高性能变体（按算法目标选择实现、待 S-COD 认证；可含宽松许可 C：libdeflate/zstd 及按门槛判定的 brotli/lz4/liblzma）与 PR 纯 Rust 变体（零第三方 C/C++ 编解码）两个一等产物**；所有 C++/受限许可后端（7-Zip C++、unrar、bzip2 C）均不进默认分发。逐算法选型、门槛与纯 Rust 收敛路线以 [06-dual-mode.md](./06-dual-mode.md) 为准。旧 v1.x"默认仅 C zstd"口径**废止**。

---

## 1. GUI 选型：CPUI 主方案与退路条件

### 1.1 CPUI 事实基线（访问 2026-12-29；详见 tech-research §1）

- **项目**：`https://cpui.io`、`https://github.com/DEEIX-AI/cpui`；crates.io `cpui` 0.4.3（2026-12-21）[A]；许可 **Apache-2.0**[A]；Rust 原生、**纯 CPU 立即模式**自绘 GUI（不依赖 webview/GPU）；仓库约 3.1k stars（GitHub API `stargazers_count=3073`，2026-12-30，与 tech-research §1 统一口径）、34 个 workspace crate、9 个 locale（含 zh-CN）[A/B]。
- **平台**：官方声明 Windows 10、macOS 13、Linux glibc 2.28 均 "Verified"；CI 三平台构建[B]；独立 installer/updater 不自带（只提供打包指引：cargo-packager / NSIS / dmg / deb / AppImage）[B]。**不是** Tauri 式 webview，也**不是**系统原生控件；中文 IME、输入法候选窗、高分屏、macOS 10.15、Linux 旧发行版未实测 → **S-1/S-2/S-6**。
- **能力核查（对我们必需）**：Table/VirtualList（行虚拟化 API）、Tree、多选、排序、右键 Context Menu、拖入 Drop、**文件拖出 DragOut**、原生文件对话框、剪贴板、i18n、AccessKit（无障碍树）在 API/示例中存在[A/B]；但 **100k 行滚动性能、拖出到 Explorer/Finder/文件管理器、原生对话框在各平台的表现、中文 IME、无障碍实际可读性** 全部未实测 → K-1..K-7（§1.4）。
- **已知限制/风险**：(1) 项目仅约 1 个月大（0.x），API 可能破坏性变更；(2) 单一组织维护；(3) 文档与示例密度低于 egui/Tauri；(4) 非原生控件，系统观感/平台细节需适配；(5) **Ziplyn v1.1.1（MIT，2026-12-26）已发布 Win/macOS/Linux 构建**（Win NSIS/MSI/MSIX/portable、macOS dmg、Linux deb/AppImage/CLI；B 2026-12-30 核 release 资产），为 CPUI 跨平台可运行提供更强旁证；但项目 2026-12-18 才创建，样本不能当成熟度/质量证明；(6) 拖出/对话框/菜单集成等桌面能力依赖 `cpui-desktop`，成熟度待 Spike；(7) 许可 Apache-2.0 要求保留 LICENSE/NOTICE（如有）与版权声明；不借用 "CPUI" 商标做背书（见 §7）。
- **为什么仍选 CPUI**：用户明确优先 Rust+CPUI；Ziplyn（MIT；CPUI 壳 + ziplark-core 引擎）证明同类产品形态在三平台可运行；控件面覆盖压缩管理器所需；纯 CPU 自绘带来小包体/低内存潜力[B]；与 Rust 类型系统一体化，无 JS 桥。

### 1.2 对比：为什么暂不优先其他方案

| 方案 | 版本（2026-12-29） | 许可 | 形态 | 不优先的理由 | 作为退路的成本（估，[推断]） |
|---|---|---|---|---|---|
| **CPUI** | 0.4.3 | Apache-2.0 | 纯 CPU 立即模式、Rust 原生 | **主选**（§1.1） | — |
| egui | 0.38.1 | MIT OR Apache-2.0 | 立即模式，GPU（eframe/wgpu/glow） | 成熟度最高，但不是纯 CPU；原生控件/无障碍/拖出要额外 crate（rfd/egui_extras/egui_dnd 等）；与用户"CPUI 优先"不符 | **第一退路**：立即模式心智相近，重写 `desktop-*` 视图层；2–4 人周（待迁移 Spike 校准）。**退路代价**：GPU/立即模式——VDI/RDP/无 GPU 环境可用性需 v0.1 Spike 验证，不通过则该退路不成立；拖出仍需平台 crate（rfd/egui 拖出适配），换框架未必解决 K-4 |
| Iced | 0.14.0 | MIT | 保留模式，Elm 架构 | 架构更重，控件生态较小；原生 AccessKit 集成是优点 | **第二退路**：视图+消息模型重写；4–6 人周 |
| Tauri | 3.0.0-alpha.7（主线仍 alpha；稳定线 2.x） | Apache-2.0 OR MIT | Web 前端 + Rust 后端 | 系统 WebView 差异、需 JS/HTML 栈、内存/体积通常更高；仅"必须 Web UI"时选 2.x | 6–10 人周 |
| Slint | 1.19.1 | 本次未核（公开信息为 GPLv3/商业/免版税多许可，[待验证]；S-11/法务确认） | 声明式 DSL + 代码生成（Winit 后端、FemtoVG/软件渲染） | 引入 DSL/代码生成与许可评估；不优先；**但 HatchZip（203k 行 Rust、三平台壳+CLI、macOS 签名公证、SBOM/attestation）用 Slint ~1.19.1 + winit + FemtoVG/软件渲染 而非 CPUI/egui/Tauri，作为现实数据点（analysis-a-r2 §9.1，A 级 E74）** | 退路候选（与 Iced/Tauri 并列评估）：视图层重写 + DSL/代码生成，估 4–8 人周（[推断]，待迁移 Spike 校准）；前提：许可可接受（法务） |
| 原生包装（Win32/Cocoa/GTK） | — | — | 每平台一套 | 三平台三套 UI，成本最高 | — |

> 结论：CPUI 主选；egui 第一退路（同为立即模式、社区成熟）；Iced 第二；Tauri 仅当"必须 Web UI"；**Slint 列为并列退路候选**（采纳 analysis-a-r2 §9.1：HatchZip 的 Slint 实践为数据点，不否决 CPUI，仅在 T1/T2a/T4 触发时与 Iced/Tauri 同轮评估；许可须先经法务确认）。

### 1.3 决策表：CPUI 主选、锁定 0.4.x、退路触发（与 tech-research §1.7 一致）

**默认决策（生效）**：UI 壳采用 **CPUI `=0.4.3`**（crates.io 锁定，不用 git/path 依赖）；`tuckvyn-*` 核心与 `tuckvyn-desktop` 物理隔离（02 §2）；每个里程碑做一次升级窗口评估（仅 0.4.x patch；0.5 需迁移评估）。**P0 开工即锁 0.4.x——只要 v0.1 Sprint 0 的 S-1..S-6 全部通过就锁定当前 0.4.x patch，不等待 30 天观察期**；若未通过，按下表触发退路评估。锁定不等于永不升级；每里程碑一次评估、每次升级跑同一套 UI 冒烟与性能用例。

| 编号 | 触发条件（任一命中即启动退路评估） | 观察方式/时限 | 退路动作 |
|---|---|---|---|
| T1 | 任一目标平台无法构建/稳定启动，或中文 IME、文本渲染、高分屏存在阻塞缺陷，且发布版/主干 **30 天未修复**或连续 2 个 minor 未解决 | S-1/S-2/S-6；CI 三平台 | 冻结 CPUI 版本，切第一退路 egui |
| T2a | 关键能力缺口无法在应用层补齐：拖入、文件对话框、右键菜单、100k 行 Table 性能不达标，或 CPUI 无对应能力且无法用低风险方式补齐 | S-1/S-2/S-3/S-5（**文件拖入、原生目录对话框、右键菜单为必须通过的 Spike**） | 启动 egui 迁移评估（第一退路）；保留 CPUI 版本冻结 |
| T2b | **仅**文件拖出（DragOut）不可用 | S-4（**文件拖出为必须通过的 Spike**） | 按 K-4 降级：解压到私有临时目录 / 先解压再拖出（退出时 + LRU 清理，配额见 01 AC-P-05/06），在 01 P1 拖出条目写明降级验收；**不换框架**，除非拖入也不可用（此时按 T2a） |
| T3 | 版本升级破坏性变更 ≤2 人周内无法迁移，或每 2 个 minor 必破坏我们使用的公共 API | 升级评估记录 | 冻结旧版或切退路，登记技术债 |
| T4 | 维护中断：仓库 **30 天无提交 且 无 release 且 我方 issue 无回应**（起算 = 最后一次提交/回应）；或许可变更/安全事件未响应 | 每月巡检；30 天自记录日起算 | 冻结当前版本，启动 egui 迁移评估（先过 VDI/无 GPU 验证） |
| T5 | 无障碍（Table/Tree 可读、键盘可达）在 CPUI 下无法通过验收 | S-6 + 评审 | 评估补丁/自研适配；仍不行切 Iced（原生 AccessKit）或 Tauri |

**迁移成本可控的前提（硬约束）**：CPUI 类型只出现在 `tuckvyn-desktop`；`tuckvyn-app` 对外暴露命令/事件/视图模型（纯 Rust 类型），不暴露 `cpui::Ui`（02 §2.1、§5）。退路顺序：**egui（2–4 人周）→ Iced（4–6 人周）→ Tauri 2.x 稳定线（6–10 人周）**；成本为 [推断]，由 v0.1 迁移 Spike（半天，抽 3 个视图做 egui 原型）校准。

### 1.4 CPUI 风险与必须验证的 Spike（K 系列，映射 05 §2）

| ID | 待验证项 | Spike 判据（通过条件） | 不过的后果 |
|---|---|---|---|
> **Spike 编号映射（04 的 K 系列 → 05 §2 的 S 系列）**：K-1 → S-1/S-13（三平台打包/签名）；K-2 → S-1/S-2（大列表/高 DPI/CJK/Table/多选）；K-3 → S-3（拖入/原生对话框）；K-4 → S-4（文件拖出）；K-5 → S-1/S-2（IME/剪贴板/更新速率）；K-6 → S-6（无障碍）；K-7 → 升级评估（并入 S-1 回归）。退路触发中的 S 编号一律以 05 §2 为准。

| K-1 | 三平台构建/启动与打包 | Win10/11、macOS 13+（arm64/x64）、Linux glibc 2.28（deb/AppImage）各产出可启动安装包；首启 ≤1s（目标，S-1 校准） | T1 退路 |
| K-2 | 100k 行虚拟 Table 滚动/排序/多选 | 100k 行数据加载后滚动/排序/多选 **P99 帧 ≤16.7 ms**（与 05 S-1/01 AC-Q-01 统一；A §7 P2-5），内存预算见 02 §7；无逐帧卡顿 | T2a；必要时应用层分页/虚拟化 |
| K-3 | 原生文件对话框（Win/macOS/Linux）、右键菜单 | 打开/保存/选择目录在目标桌面环境可用；菜单可键盘操作 | T2a；退路或应用层补丁 |
| K-4 | **拖入与文件拖出** | 从 Explorer/Finder/Nautilus 拖入多文件触发；**从归档条目拖出到文件管理器（VirtualFile/LocalFile 语义）在 Win/macOS/Linux 可落地**；拖出限制（仅本地临时文件 vs 虚拟文件）记录在案 | **拖入不可用 → T2a**；仅拖出不可用 → T2b（K-4 降级，不换框架；01 AC-P-06） |
| K-5 | 中文 IME、字体/缩放、高分屏 | 中文拼音输入可用；125%–200% 缩放下布局不破；CJK 文件名渲染正确 | T1 |
| K-6 | 无障碍（AccessKit）键盘/读屏 | 关键操作键盘可达；AccessKit 树可被平台读屏读出任务状态/列表 | T5 |
| K-7 | 升级兼容 | 0.4.x 内 patch 升级不改我们使用的 API；记录 changelog 评估 | T3 |

> K-4 特别说明：**文件拖出（DragOut）是 P1 承诺的前置，必须在 v0.1 末前由 Spike 给出结论**；若 CPUI 的拖出在某个平台只能"拖出本地临时文件"，则该平台采用"先解压到私有临时目录再拖出并在退出时清理"的降级实现，产品文案不得承诺"虚拟文件拖出"；**仅拖出不可用按 T2b 走 K-4 降级，不换框架**（01 AC-P-06；05 S-4/§3）。
>
> egui 退路代价（见 §1.2/§1.3）：egui/eframe 默认依赖 GPU 渲染，与 CPUI「纯 CPU 立即模式」前提不同；若触发迁移，v0.1 迁移 Spike 须先在 **VDI/RDP/无 GPU 的 Windows VM 或软件 OpenGL** 上验证 egui 能启动且 100k 列表性能可接受，**不通过则该退路不成立**（转 Iced/Tauri 评估）；拖出在 egui 下仍需平台 crate，不保证比 CPUI 容易解决。

> 性能口径注：**多线程解压不在 P0**；P0 解压/压缩为单任务单 worker 串行条目流，多任务并发由任务池提供；单归档内多线程解压（固实块/分片并行）列 P1/P2 性能评估，目标值见 00 §4 与 05 §2 S-12。

---

## 2. 双模式优先：分层与边界（v2.0，以 06 §2/§7 为准）

| 层 | 内容 | 默认分发 | 说明 |
|---|---|---|---|
| **HP · 高性能变体（默认）** | 按算法目标选择（待 S-COD 认证）：libdeflate（Deflate）、zstd C（Zstd 读/写）、lzma-rust2（LZMA/XZ，S-COD-3 未达则切 liblzma）、libbz2-rs-sys（BZip2）、RustCrypto（AES/CRC）、brotli/lz4_flex（Brotli/LZ4，S-COD-4/5 判定是否切 C） | ✅ 默认 | 用户期望的"快"；新增默认 C 仅 libdeflate、zstd，及按门槛判定的 brotli/lz4/liblzma（06 §7.1） |
| **PR · 纯 Rust 变体（一等）** | 零第三方 C/C++ 编解码：zlib-rs（Deflate）、ruzstd（Zstd 读；写关闭直到 G4）、lzma-rust2、libbz2-rs-sys、brotli、lz4_flex、RustCrypto | ✅ 同期发布（v0.2 预览） | 合规/审计/静态链接/无法使用 C 工具链的场景；能力缺口显式（06 §6） |
| 路径 2 · opt-in C++ | unrar（独立组件，AC-P-07）；7-Zip C++ 不在 P0/P1 | ❌ | 法务签字；见 §5 |
| 不选/停更 | lzma-rs、xz2、sevenz-rust 0.6.1、C lz4（PR）、unar（crates.io，非 RAR）、bzip2-sys、bzip2-rs 特性 | ❌ | 见 §3 |

**构建变体与 feature flags（冻结口径，AC-P-01，06 §7）**：

- 变体由 `tuckvyn-codec-suite` 的互斥 feature 决定：`mode-hp`（默认）与 `mode-rust`（PR），app/desktop/cli/mcp 只转发；`mode-rust` 排除 `zstd-sys`/`libdeflater`/`brotli-sys`/`lz4-sys`/`liblzma-sys`/`unrar*` 等 C 编解码 crate（**整 crate 排除**，非仅关闭子特性；白名单 06 §7.3）。禁止 `--all-features`（09 §4.2）。
- 容器与压缩解耦：`zip` 容器保持 `default-features=false` + 显式特性（`aes-crypto,bzip2,deflate,deflate64,lzma,ppmd,xz,time` + HP 的 `zstd`）；PR 若 `zip` 的 zstd 读路径无法接 `ruzstd`，则 PR 关闭 `zstd` 并经 `CodecProvider`/最小 fork 实现 ZIP-ZSTD 读（S-COD-0）；`flate2`/`bzip2`/`sevenz-rust2`/`lzma-rust2` 两变体共用，仅编解码实现不同。
- 两变体均禁止：`bzip2-rs` 特性（C）、`bzip2-sys` crate、`legacy-zip`、`unrar`/`unrar-sys`（除路径 2）、`lzma-rs`、`xz2`。
- CI：`cargo tree -e features` 分 crate 与 feature 两组断言（HP 期望 C 依赖白名单；PR 断言无 C 编解码 crate）；`cargo deny` 分变体（01 AC-P-01、05 §4.6、06 §7.3）。
- 公开 API 不因变体破坏：应用仅见 `CodecProvider` 与 `CodecCaps`（经 suite 取得；02 §5、09）。

**bzip2 说明（保留，评议 D-P1-1）**：`bzip2` crate 0.6.1 的 `default = ["dep:libbz2-rs-sys"]`（纯 Rust 重实现，许可 bzip2-1.0.6）[A]；`zip` 的 `bzip2` 特性 → `bzip2/default` → `libbz2-rs-sys`；命名为 `bzip2-rs` 的 `zip` 特性反而启用 `bzip2/bzip2-sys`（C）。**这是命名陷阱**：两变体都用 `zip` 的 `bzip2` 特性（纯 Rust），绝不启用 `bzip2-rs`。`libbz2-rs-sys` 许可为 bzip2-1.0.6，**须法务确认条文、随包附文本与署名、写入 NOTICE（S-11）**。
---

## 3. 压缩库矩阵：决定、禁用与风险

（版本/许可/维护的完整证据见 tech-research §2.1；下表是决策摘要，访问 2026-12-29，2026-12-30 复核 bzip2/zip 源码。）

| 领域 | 采用 | 版本 | 许可 | 纯 Rust | 关键决定/备注 |
|---|---|---|---|---|---|
| ZIP 容器 | `zip` | **9.10.1** | MIT | 主逻辑纯 Rust | `default-features=false`+显式特性；**禁用 `extract()` 系列**；`ZipStreamReader`/`ZipReadOptions::enforce_header_consistency(true)`（0548）；AES 认证码校验（0545）+ 提前 EOF/空 AES 不提交明文；ZIPX/不支持的压缩方法明确报错（无静默回退） |
| DEFLATE/gzip（HP 默认） | `libdeflate` 经 `libdeflater` | 1.27 / 1.27.1 | MIT | ❌ C（随源码静态编译） | HP 压缩/解压；自述解压领先 zlib/zlib-ng；与 zlib-rs 直接对比待 S-COD-1；备选：解压即 zlib-rs |
| DEFLATE/gzip（PR） | `flate2` + `zlib-rs` | 1.2.0 / 0.6.10 | MIT OR Apache-2.0 / Zlib | ✅ | `flate2` 的 `zlib-rs` 后端（`zip` 的 `deflate` 特性同）；备选 miniz_oxide；不启用 C `zlib`/`zlib-ng`；zopfli 随 `deflate` 编入，P0 不用最高档 |
| XZ/LZMA | `lzma-rust2` | 0.27.0（直锁） | Apache-2.0 | ✅ | 替代停更 `lzma-rs`/`xz2`；7z 的 LZMA/LZMA2 经 `sevenz-rust2` 用 0.27；**zip 9.10.1 依赖 `^0.26.0`，预期 0.26.x/0.27.x 两份并存（见本节末注）** |
| LZMA 备选（HP） | `liblzma` | 0.4.9 | MIT OR Apache-2.0 | ❌ C 绑定 | 仅当 S-COD-3 显示 `lzma-rust2` 未达 100% 时 HP 切换；PR 仍 lzma-rust2（差距登记）；默认不启用 |
| Zstd（HP 默认） | `zstd` | 0.14.6（→ `zstd-safe` 8.5.0 → `zstd-sys` 2.2.1+zstd.1.6.0/C 1.6.0） | BSD-3-Clause | ❌ C | HP 读/写；版本口径：8.5.0 是 `zstd-safe`，`zstd-sys` 是 2.x |
| Zstd（PR） | `ruzstd`（读兜底）；候选 `zstd 0.14.6 + rust-backend`（=libzstd-rs-sys 预发布，S-COD-2）；写不启用直到 G4 | 0.9.1 / 0.0.1-prerelease.2（候选） | MIT OR Apache-2.0（ruzstd）；BSD-3-Clause（libzstd-rs-sys，已核） | ✅ | PR 读可达；写关闭直到 G4（06 §5/§5.3）；候选经发布版+审计+fuzz+S-COD-2 达标才进 PR；`zstd-rs` 0.1.0（Avarok）仅观察（自述慢 1.5–2.3×）；「2027 Q1」为未核实自述，不作承诺 |
| bzip2 | `bzip2` | 0.6.1 | MIT OR Apache-2.0（crate）；`libbz2-rs-sys` 0.2.8 为 bzip2-1.0.6 | 默认纯 Rust | 禁用 `bzip2-rs`/`bzip2-sys`；许可文本法务确认 + NOTICE |
| LZ4 | `lz4_flex`（两模式）/ C `lz4`（HP，S-COD-4 判定） | 1.0.1 / 1.28.1 | MIT / BSD-2-Clause | PR ✅ / HP 可选 C | 读两模式 P0（tar.lz4/单流 .lz4，v0.3）；7z LZ4 随 S-9；C 仅当 S-COD-4 快 >10% 且许可/体积可接受 |
| Brotli | `brotli`（两模式）/ `brotli-sys`（HP，S-COD-5 判定） | 9.1.6 / 0.3 | MIT | PR ✅ / HP 可选 C | 容器内 Brotli（zip 方法 12 等）；读 P1 |
| libdeflate | `libdeflater` | 1.27.1 | MIT | ❌ C | HP 默认 Deflate 后端（06 §4）；体积/许可/SBOM 分变体 |
| TAR | `tar` | 0.4.47 | MIT OR Apache-2.0 | ✅ | 只用解析；落盘自研 |
| 7z | `sevenz-rust2` | **0.30.0** | Apache-2.0 | ✅ | MSRV 1.93；唯一默认读写；见 §4 |
| PPMd | `ppmd-rust` | 1.6.0 | CC0-1.0 OR MIT-0 | ✅ | 随 `zip` `ppmd`；保留署名 |
| Deflate64 解压 | `deflate64` | 0.1.12 | MIT | ✅ | 随 `zip` `deflate64`；不开放写 |
| zopfli | `zopfli` | 0.8.4 | Apache-2.0 | ✅ | 随 `zip` `deflate` 特性编入（纯 Rust）；P0 不选用 `deflate-zopfli` 档位（仅走 flate2 默认档）；P2 最高档再启用 |
| RAR 读 | `rars` | 0.13.6 | Apache-2.0（法务核对中） | 自述纯 Rust（待证） | **特性子集待 S-10 前置验证 P-0 核实**（默认 `write, parallel, recovery, encryption, cjk-names`；不得启用 `write`；见 §5 注）；过 S-10 四门槛才进 P1 默认 |
| RAR 读（opt-in） | `unrar` | 0.5.8 | 包装 MIT OR Apache-2.0；内嵌 UnRAR restriction | ❌ C++ | 不进默认分发；见 §5 |
| 已停更/不选 | `sevenz-rust` 0.6.1、`lzma-rs` 0.3.0、`xz2` 0.1.7、`lz4`（C）、`unar` 0.1.2、`liblzma` 默认 | — | — | — | 见 tech-research §2.1 |

> **`lzma-rust2` 版本并存（A §7 P1-2 / 评审员第 5 轮口径）**：`zip` 9.10.1 依赖 `lzma-rust2 ^0.26.0`（解析 0.26.x），我方为 `sevenz-rust2` 直锁 `lzma-rust2 ^0.27` → `cargo tree -d` 预期出现 **0.26.x 与 0.27.x 两份**（7z 走 0.27，ZIP 走 0.26）。S-11 给出 `cargo tree -d` 期望输出并评估体积/审计成本；或把直锁对齐 0.26 并核对 `sevenz-rust2` 兼容范围（若允许则统一）。**在此之前不声称"单一版本"。**

**ZIP 安全基线（必须写进 `Cargo.toml` 与 CI）**：`zip =9.10.1`（`>=9.0.5` 是 0548 最严下限；锁定最新 patch）；**产品代码禁止调用** `ZipArchive::extract`、`extract_file`、`extract_unwrapped`、`ZipStreamReader::extract` 等直接落盘 API（CI `grep`/clippy 规则 + 代码评审）；只读 entry 流并写入自研安全管道（03 §3.5）。`zip` 相关 9 条 RustSec 公告（2025 年 1 条 0168 + 2026 年 8 条 0367/0368/0369/0429/0545/0546/0547/0548）见 tech-research §2.5；`cargo-audit`/`cargo-deny` 进 CI，目标**零未修复 high/critical**。

**Ziplyn 同名消歧（评议提醒）**：设计文档中 "Ziplyn" 指参考产品 `Astral-Yang/ziplyn`（Rust + CPUI 壳 + `ziplark-core` 多格式引擎；**MIT**；v1.1.1，2026-12-26；Win/macOS/Linux 均有发布物（可用性/质量未经本机实测，平台结论仍以 S-1..S-6 为准）；RAR 只读经官方 UnRAR C++（`unrar_sys`））[A/B：B 2026-12-30 核 LICENSE/API/README/releases]；**不是**任何名为 `zip`/`zip-rs`/`ziplyn` 的依赖（crates.io 同名 `ziplyn` 为不同项目）。**本设计不依赖、不拷贝 Ziplyn/ZipLark 代码**：二者均为 MIT（`zhitongblog/ziplark` 亦 MIT[A]），MIT 允许再分发但须保留版权/许可声明；不引用是**独立实现政策**（避免来源混淆与审查负担），**不是因 GPL 传染**。同理不使用其 RAR 相关代码（UnRAR 派生隔离见 §5）。

---

## 4. 7z 写入策略：`sevenz-rust2` 唯一默认

（完整对比见 tech-research §2.6；格式分期见 03 §2.1。）

| 方案 | 许可/构建 | 能力 | 决定 |
|---|---|---|---|
| **A. `sevenz-rust2` 0.30.0** | Apache-2.0；纯 Rust；MSRV 1.93；单一维护者 | LZMA/LZMA2/BZIP2/PPMd/DEFLATE/LZ4/ZSTD（feature，经 `CodecProvider` 注入编解码实现）、BCJ 过滤器、AES-256、固实、`compress_to_path_encrypted`；多卷/加密头/恢复记录未证实 | **两变体默认且唯一默认 7z 实现**；P0 读 + 开放 LZMA2 写 + 可选 AES-256 + 固实缺省；**PR 的 Zstd 写关闭（G4）**、BZIP2/DEFLATE 走 PR 端口；S-9 验证互通（含 PR） |
| B. 自研 7z 容器 | 工作量最大 | — | 不选；只做上游贡献/fork 兜底 |
| C. 封装 7-Zip C++（`7z.dll`/源码） | LGPL-2.1+（含 unRAR restriction 片段）；静态/修改有重链接义务；C++ 构建 | 完整 | **不默认**；仅 S-9 触发条件满足后作为 **opt-in 外部后端**（动态加载或独立 helper 进程），不进默认分发 |
| D. 用户自装 7z CLI | 依赖用户 | 完整 | P2 疑难包重试选项，非默认 |

- **触发 C 的条件（A §7 P2-6 细化）**：S-9 显示 `sevenz-rust2` 在 P0 **必需方法**（LZMA2/DEFLATE）与 P0 必需场景（7-Zip 26.06 与 Bandizip 8.03 生成的 LZMA2/AES 单卷包）**互通失败率 > 0**，或出现不可接受的数据损坏/静默错误/性能差距，且上游 30 天内无修复路径。**仅可选读方法（BZIP2/PPMd/LZ4/ZSTD 等）失败时，只把该方法降 P1 并同步 03 §1.2 与 AC-F-02/03，不触发整体 C++ 评估**；数据损坏/静默错误一律阻断。做法：动态库/独立进程封装，源码与 license 随包，默认构建不启用，法务确认 LGPL 合规（提供源码获取方式）。若 S-9 仅证明 **AES-256 写入** 或 **固实写入** 不满足 P0：**优先收窄 P0 承诺**（该能力降 P1/已知限制），**不因此引入 C++**，除非同时满足触发条件。
- **`sevenz-rust` 0.6.1 禁止选用**（维护者声明停止维护）；`lzma-rs`/`xz2` 同属停更。
- **MSRV 策略**：全仓 `rust-version = "1.93"`；CI 固定 1.93.x + stable；`sevenz-rust2` 若未来升级要求更高 MSRV → 单独评估（可接受则升级，否则降级该 crate 并重新评审）；其余依赖的 MSRV 均 ≤1.93[A]。不为兼容旧工具链而放弃 `sevenz-rust2`。

---

## 5. RAR 策略与许可边界（评议硬门槛）

| 路径 | 组件 | 许可（包装 vs 底层） | 分发 | 触发/条件 |
|---|---|---|---|---|
| 路径 1（默认候选，**P0：v0.2 起**） | `rars` 0.13.6，**显式特性子集（不含 `write`；由 S-10 P-0 核实后冻结）** | crate Apache-2.0；**仓库 LICENSE 文本与贡献者来源须法务核对** | 过 S-10 四门槛后进默认构建（HP 与 PR 两个变体同用；`rars` 自身无 C 依赖） | 见下；未过 → 路径 2 opt-in（AC-P-07） |
| 路径 2（opt-in） | `unrar` 0.5.8 + 内嵌 UnRAR C++；独立 feature/crate `format-rar-unrar` | 包装 MIT OR Apache-2.0；**底层 UnRAR restriction**（非 OSI 自由许可；不得用于重建 RAR 压缩算法；分发须在文档与源码注释声明） | **默认分发不含**（定义见本表下方）；可经用户显式勾选安装（若随安装器提供：默认不勾选、须法务签字、独立 UnRAR 许可/restriction 文本与 SBOM 分项）或作独立可选组件下载；CI 断言默认安装包/SBOM 不含 `unrar`/`libunrar` | 路径 1 未过时启用；需法务签字、随附 UnRAR 许可文本与 restriction、README/源码注释声明；法务否决路径 2 → 回产品层重议"替代 Bandizip"目标 |
| RAR 写入 | — | — | 不做 | 不进入 P0/P1/P2（成熟度 + 专有算法/法务） |

> **"默认分发"唯一定义（五处一致）**：默认分发 = **默认构建二进制 + 默认安装流程**（默认不安装任何 UnRAR 派生组件）。路径 2 组件若随安装器提供，必须**默认不勾选、用户显式选择**、独立 UnRAR 许可/restriction 文本与 SBOM 分项，且 CI 校验默认产物与默认安装包/SBOM 不含 `unrar`/`libunrar`；不随默认安装包提供亦可。**路径 1 未过时不得静默砍掉 RAR**：转路径 2，或法务否决路径 2 时回到产品层重议"替代 Bandizip"目标。

**S-10 四门槛（任一未过 → 路径 1 不进默认；转路径 2，或法务否决路径 2 时回到产品层重议"替代 Bandizip"目标，不得静默砍掉 RAR 读取）**：
1. **兼容性**：RAR4/RAR5 格式（含 WinRAR 7.x 生成的 RAR5；应表述为格式版本而非"RAR7"）、固实、加密、分卷、损坏包；与 WinRAR 7.30 / UnRAR 对照，语料 N≥300，**正确率 ≥99% 且零静默错误/无 panic**（判据细节见 05 §2 S-10）。
2. **许可/来源**：crate LICENSE 与仓库 LICENSE 文本一致；依赖树无 UnRAR 派生件；最终特性集不含 `write`（经 P-0 核实，见下注）。
3. **纯 Rust 声明**：`cargo tree` 无 C/C++ 构建依赖，可复现构建；**通过前不得称"纯 Rust RAR 读取"**。
4. **法务**：RAR 专有算法与独立实现可分发性的书面意见；通过后随包附 `rars` 许可与声明。

> **`rars` 特性子集（D-B-R3-2，P1，v1.3 处理）**：默认特性为 `write, parallel, recovery, encryption, cjk-names`（B 2026-12-30 取自 crates.io 特性字段 E38/E49；本文件同日在本环境直连 crates.io 与 raw.githubusercontent 两次超时，**未取得 0.13.6 Cargo.toml 源码级定义，标为待验证**）。可见 `default-features=false` 在关闭 `write` 的同时也关闭 `parallel/recovery/encryption/cjk-names` 四个读向特性，与 S-10 要求覆盖加密/分卷/Unicode 名冲突。**自 v1.3 起不再把 `default-features=false` 当作最终配置**；处理为 **S-10 前置验证项 P-0**（v0.2 前，先于兼容性语料）：①取得 `rars` 0.13.6 的 Cargo.toml 与源码，列出每个特性实际作用与传递依赖（encryption/cjk-names/recovery 是否读必需）；②若读能力需要其中若干特性，改用**显式特性子集** `default-features=false, features=["<读所需特性>…"]`（不含 `write`），用**编译期断言**（不启用 `write` 时引用其写 API 必须编译失败，如 `#[cfg(feature="write")] compile_error!(...)` 的反向探针或 trybuild 负例）+ `cargo tree -e features` 证明 `write` 及其独有依赖未启用；③S-10 语料按启用特性后的能力逐项对表。**若任一必要读取能力被证实只能在 `write` 特性下获得（或特性不可分离）→ 不静默削能力，升级为设计变更（S-10 判定不通过 → 路径 2 或重议 P1 范围）**，不得为读能力在默认构建中启用 `write`。此结论交评审员裁决。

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
- **发布物（v2.0，v2.1 名称统一）**：每平台两种变体——**HP `Tuckvyn`（默认）** 与 **PR `Tuckvyn-rust`（纯 Rust，一等产物；v0.2 预览起）**；"关于"页与 `--version --json` 展示构建模式、`CodecCaps` 与 G 表摘要（03 §2.3、06 §6/§7）。Linux musl 静态包为 PR 候选（v1.x）。
- 构建可复现：锁 `Cargo.lock`、固定工具链、SBOM 分变体（`cargo-cyclonedx` 或 `cargo-sbom`）、第三方许可清单（`cargo-about`）；CI 产出 `licenses.html`/`NOTICE`（分变体）；PR 构建断言零 C 编解码 crate（AC-P-01）。

---

## 7. 许可合规与供应链

**依赖引入规则（冻结）**：
1. 新增依赖须在 PR 说明用途、维护状态、许可、纯 Rust/C 状态；默认构建新增 C/C++ 依赖需架构评审；GPL/AGPL/UnRAR restriction 派生代码**不进默认构建**。
2. 版本在 `Cargo.toml` 用精确或 `~` 锁关键安全依赖（`zip =9.10.1`、`sevenz-rust2 ^0.30`、`bzip2 ^0.6`、`zstd ^0.14`、`lzma-rust2 ^0.27`、`cpui =0.4.3`），`Cargo.lock` 入库。
3. 每月一次 `cargo-audit` + `cargo-deny`（advisories/bans/licenses）；high/critical 未修复 → 阻断发布，评估降级/替换（05 风险 R-9）。
4. `cargo tree -e features` 断言两档构建（01 AC-P-01）；`cargo tree -i unrar` 必须为空（默认）。
5. SBOM（CycloneDX JSON）随每个 release 发布；第三方许可清单 + NOTICE 随安装包与应用内"关于"页。
6. 淘汰清单：`sevenz-rust` 0.6.1、`lzma-rs`、`xz2`、crates.io `unar`、`legacy-zip`、`bzip2-rs`、`bzip2-sys`、`lz4`（C，仅 PR 禁止；HP 视 S-COD-4）、PR 中的 `liblzma`/`zstd-sys`/`libdeflater`/`brotli-sys`/`lz4-sys`。
7. 双变体许可：HP 新增默认 C 依赖（libdeflate MIT、zstd BSD-3，及门槛判定的 brotli MIT/lz4 BSD-2/liblzma MIT/Apache）各附许可文本与 NOTICE；PR SBOM 与 `cargo tree` 断言无 C 编解码 crate；SBOM 以构建变体分档发布（06 §7.3）。

**CPUI 许可（Apache-2.0）**：分发时保留 LICENSE 与版权声明，若上游存在 NOTICE 文件则随附其内容；修改 CPUI 源码（若打补丁）需标注修改；**不得使用 CPUI 名称/logo 暗示背书**（商标，待品牌确认；产品名 Tuckvyn 需商标检索）。

**Ziplyn/ZipLark 参考边界**：只读它们的公开 README/许可/交互；**不复制代码**（Ziplyn MIT、ZipLark MIT；MIT 允许再分发但须保留声明，本设计按独立实现政策不引用其代码与资产）。两者的 RAR 读取都走官方 UnRAR/libunrar 类组件，本设计**不通过参考/借用它们间接取得 UnRAR 派生实现**。本设计不依赖它们作为运行时组件。

---

## 8. 关键假设与 Spike 映射（汇总；详见 05 §2）

| 假设/风险 | 证据 | 验证（Spike） | 未过的后果 |
|---|---|---|---|
| CPUI 0.4.3 三平台可交付、控件满足 | 官方平台声明/API[A/B]；Ziplyn（MIT，v1.1.1）已发布 Win/macOS/Linux 构建[A：B 核 release]，但项目极年轻、不构成成熟度证明 | S-1..S-6 / K-1..K-7（v0.1） | 退路 egui（§1.3） |
| CPUI 文件拖出/拖放/原生对话框可用 | API 存在[A/B]，未实测 | K-3/K-4（v0.1，**必须**） | 拖出降级实现或退路 |
| `sevenz-rust2` 0.30 与 7-Zip 26.06/Bandizip 8.03 互读 | README[A]；未实测 | S-9（v0.1） | 7z 写入/高级能力降 P1、已知限制；触发 C++ 条件才引入外部后端 |
| `rars` 0.13.6 可作 P0 默认 RAR（含许可/来源） | README/crates[A/B]；四门槛 | S-10（v0.2 前） | 转路径 2 opt-in `unrar`（AC-P-07） |
| 纯 Rust 后端性能达标（Deflate/Zstd/LZMA/BZip2/Brotli/LZ4/AES） | 多为官方自述[A]；未实测 | S-COD-1..6（v0.2，K-0.2-07） | PR 不改变实现，登记差距（G 表）；HP 按门槛切 C 或维持；zstd 写关闭直到 G4 |
| 两变体可构建、PR 零 C 编解码、HP 仅白名单 C | `cargo tree` 源码核对[A]；实际构建未做 | S-COD-0/6、S-11（v0.1/v0.2） | 调整 feature/最小 fork（S-COD-0）；记录例外 |
| 打包/签名/公证三平台可行 | cargo-packager 文档[B] | S-13（v0.1–v1.0） | 改用各平台原生打包脚本，不阻塞架构 |
| 用户愿迁移/可替代 Bandizip | 弱证据 | H1 用户研究（立项前） | 产品定位/定价重议（不进架构） |

---

## 附录 A：依赖草案（v2.0 双变体；不构建；版本以 2026-12-29 核查 + 06 复核为准）

```
[workspace]  resolver = "2"   rust-version = "1.93"
# features（workspace 级；互斥）：
#   default = ["mode-hp"]；mode-hp = ["tuckvyn-codec-hp"]；mode-rust = ["tuckvyn-codec-rust"]
#   format-rar-rars（P0，S-10 后默认 feature）、format-rar-unrar（opt-in，永不默认）
# UI 壳
cpui = "=0.4.3"                 # Apache-2.0；仅 tuckvyn-desktop 依赖
cpui-desktop = "=0.4.3"         # 可选：原生对话框/拖出/菜单/拖放流（按 K-3/K-4 结论）
# 编解码核心（crates/codec/；各 crate 的实际 Cargo.toml 见 06 §3.1 与 09 §4）
# 装配/端口（产品唯一入口）：
# tuckvyn-codec-suite -> 按 mode-hp（默认）/mode-rust 二选一链接 provider，导出 provider()/caps()
# tuckvyn-codec       -> API 契约（trait/能力/错误），无算法依赖
# 共享纯 Rust 实现（common，按算法 feature 可选，默认空）：
#   lzma-rust2 0.27.0 / bzip2 0.6.1（→libbz2-rs-sys 0.2.8） / brotli 9.1.6 / lz4_flex 1.0.1(frame)
#   aes/ctr/cbc/hmac/sha1/sha2/pbkdf2 + crc32fast（版本随 lock 锁定）
# PR provider（mode-rust）：common + flate2 1.2.0(zlib-rs 0.6.10) + ruzstd 0.9.1（Zstd 只读，写关闭直到 G4）
# HP provider（mode-hp）：common + libdeflater 1.27.1 + zstd 0.14.6（C zstd 1.6.0）；按 S-COD-3/4/5 可切 C liblzma/brotli-sys/lz4
# conformance：dev，直接依赖两个 provider 做差分；不进产品依赖图
# 容器（format 层，两模式共用；只依赖 tuckvyn-codec API，provider 由 app 注入）
zip = { version = "=9.10.1", default-features = false, features = [
  "aes-crypto","bzip2","deflate","deflate64","lzma","ppmd","xz","time"] }   # HP 再加 "zstd"；PR 不启用 zip 的 zstd（S-COD-0）
tar = "0.4.47"
sevenz-rust2 = { version = "0.30.0", features = ["aes256","bzip2","ppmd","compress","util"] } # 编解码经端口注入；特性名 S-9 核实
# RAR（P0 读；必须过 S-10 才进默认构建）
rars = { version = "=0.13.6", default-features = false, optional = true, features = ["<P-0 冻结的读取子集：候选 parallel, recovery, encryption, cjk-names>"] }
unrar = { version = "0.5.8", optional = true }   # 仅 feature = "format-rar-unrar"；不进默认
# 安全/平台/工具
zeroize = "1"
secrecy = "0.10"                # 版本待核
getrandom = "0.4"               # 版本待核
tracing = "0.1"
thiserror = "2"
```

> 注：以上为选型视图而非完整 Cargo 清单；通用件（错误映射/流适配）与算法依赖均在 common/provider crate 内声明，版本以 06 §3.1/09 §4 为准；`bzip2` 的 `default-features = false` 会关闭 `libbz2-rs-sys` 默认后端；正确写法是 `bzip2 = "0.6.1"`（默认启用 `libbz2-rs-sys`）或显式 `features = ["libbz2-rs-sys"]`。**禁止** `features = ["bzip2-sys"]` 或 `zip` 的 `"bzip2-rs"`。依赖草案在 S-COD-0/6、S-11 时以 `cargo tree -e features` 实测后固化到 `Cargo.toml`（本阶段不写实现代码）。`secrecy`/`getrandom`/`cpui-desktop`/RustCrypto 版本须在 v0.1 锁定并与 `Cargo.lock` 一致；新增即评审。**变体归属（HP/PR）以 06 §7 为准；本草案中 `tuckvyn-codec-hp`/`tuckvyn-codec-rust` 的依赖由各自 crate 的 Cargo.toml 声明，workspace 通过可选依赖传递。**
---

## 附录 B：修订记录（本文档）

- v1.0（2026-12-30）：初版。综合 tech-research v1.3；CPUI 主选与 0.4.x 锁定/退路触发；纯 Rust 两档显式特性；bzip2 事实更正（默认 `libbz2-rs-sys` 纯 Rust，`bzip2-rs` 为 C 禁用）；`sevenz-rust2` 0.30 唯一默认 7z 写入与 MSRV 1.93；`rars` 0.13.6 `default-features=false` + S-10 四门槛（**v1.3 已改为显式读取子集待 P-0 核实**）；包装器许可≠底层许可与 UnRAR 隔离；Ziplyn 同名消歧。待评审。
- v1.3（2026-12-30）：Ziplyn 口径统一 MIT/v1.1.1/三平台发布物/CPUI+ziplark-core/RAR 经官方 UnRAR C++ 只读（D-B-R3-1）；rars `default-features=false` 同时关闭读向特性 → 显式读取子集 S-10 P-0 核实、不得启用 `write`（D-B-R3-2）；`deflate` 特性带入 `zopfli` 与 `flate2/zlib-rs` 说明、`lzma-rust2` 0.26/0.27 预期并存；T2a/T2b、T4 三条件、egui GPU/VDI 前提；性能单线程 7-Zip 26.06 主门槛口径。
- v2.0（2026-12-31，第二轮）：转为**双模式选型**（06 为最终口径）——HP 按算法目标选择（待 S-COD 认证；libdeflate/zstd C，按 S-COD-4/5 判定 brotli/lz4，S-COD-3 判定 liblzma）+ PR 零第三方 C 编解码（zlib-rs/ruzstd 读/lzma-rust2/libbz2-rs-sys/brotli/lz4_flex）；`CodecProvider` 端口（02 §5）；`pure-rust` 旧档废止 → PR 一等产物（v0.2 预览起）；zstd-rs 0.1.0 仅观察（G4 不达标风险）；libzstd-rs-sys 0.0.1-prerelease.2 入候选表（06 §7.1）；「2027 Q1 路线图」为早期自述、未再核实，不作承诺/排期；RAR 读 `rars` 提升为 P0（v0.2 起，S-10/路径 2）；bzip2 两模式相同（libbz2-rs-sys）；许可/SBOM 分变体，CI 断言 PR 零 C 编解码；附录 A 依赖草案重写。
- v2.0 rev3（2026-12-31，reviewer-r2 D-R2-05/08/12/13/14）：06 §4 表改称「目标选择；待 S-COD 认证」，HP/PR 共享纯 Rust 实现抽为 `tuckvyn-codec-common`；S-COD-0..6/SPIKE-COD-0 判定阶段由 M0 改为 08 的 v0.1/v0.2；删「每算法最优」表述；`zstd-rs`/`libzstd-rs-sys` 观察/候选口径更新（见 §1.4 注与 06 §4/§5/§7）。
- v2.1（2027-01-02）：同步 09 编解码核心复用分层——新增 `tuckvyn-codec-suite`（模式装配/默认 provider），格式层只依赖 API，app 为产品装配根；feature 归属改为 common 按算法可选（默认空）、provider 默认 full、suite 拥有 mode-hp/mode-rust；附录 A 编解码依赖草案按新分层重写；发布物名称统一为 `Tuckvyn`/`Tuckvyn-rust`。
