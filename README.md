# Tuckvyn

> 一个以安全、快速、克制为信条的跨平台桌面归档管理器，用 Rust 构建。

Tuckvyn 希望把“解压/压缩”这件小事做得足够可靠：默认就安全，操作反馈清晰，界面响应迅速，中文体验自然，并且在 Windows、macOS 与 Linux 上保持一致的心智模型。项目当前处于 **v0.3 beta 阶段**（`0.3.0-beta.1`，2027-01-02）：v0.1 内核与 CLI、v0.2 归档浏览与插件体系、v0.3 体验基线（Shell 集成、智能解压、编码检测与手动覆盖、测试报告、深色主题与高 DPI、拖出缓存、LZ4 只读）已落地；实测结论与未验证项见 [v0.3 验收测试报告](docs/v0.3-test-report.md)（历史版本见 [v0.2 报告](docs/v0.2-test-report.md) 与 [v0.1 报告](docs/v0.1-test-report.md)）。

## 愿景

- **安全默认**：路径穿越、符号链接、配额超限、不可信内容等风险在引擎层统一处理，不把安全交给第三方解压入口。
- **日常可靠**：常用格式的读取、解压、测试、创建与编辑路径都有明确的行为与验收标准，失败时给出可理解的错误与恢复方式。
- **响应迅速**：大目录、大归档、长任务不冻结界面，可取消、可观测、可恢复。
- **原生体验**：遵循各平台的文件管理、拖放、右键、关联、无障碍与高 DPI 习惯。
- **可复用核心**：编解码核心与 UI、CLI、具体格式解耦，既能服务本产品，也能被其他项目直接复用。

## 品牌标识

<p align="center"><img src="assets/branding/png/tuckvyn-128.png" width="112" alt="Tuckvyn 应用图标：蓝底白色 T 形拉链"></p>

应用图标把首字母 **T** 与**拉链**合成一个符号：上下交错的链齿咬合出 T 的横画，拉头与拉孔构成竖画；蓝底渐变与界面强调色 `#2563EB` 同族。母版 SVG、9 档 PNG、Windows `.ico`、macOS `.icns` 与生成脚本 `scripts/build-icons.py` 位于 `assets/branding/`，完整规格见 [品牌图标规范](docs/design/brand-icon.md)。

## 当前状态

- 已完成两轮产品与市场研究、PRD/MVP、总体架构、安全与格式策略、技术选型、双模式设计、功能规划、AI 交付计划与多轮评审；第二轮设计评审 P0/P1/P2 全部关闭。
- 2027-01-02 增补 **v2.1**：编解码核心复用分层与 `Tuckvyn-*` 模块命名同步，范围、工时与性能门槛不变。
- **v0.3.0-beta.1 已实现**：在 v0.1（统一编解码 API、HP / 纯 Rust 两套 provider、ZIP / TAR / TAR.GZ / GZ / 7z 读写、安全解压管道、CPUI 桌面壳）与 v0.2（归档浏览 `browse`/`cat`、内置与外部插件体系、7z AES-256 互操作修复、TAR GBK 名称修复）基础上，新增：`extract --smart` 智能解压；`--encoding auto|<label>` 名称编码检测（ZIP/TAR，GBK/GB18030/Big5/Shift_JIS/EUC-KR 候选）与手动覆盖；`test --report-json/--report-txt` 逐条测试报告；Windows 用户级 Shell 右键与打开方式（`shell install|uninstall|status|run`，不劫持默认关联）、Linux XDG / macOS 模板；桌面端深色/浅色/跟随系统主题与高 DPI 文本缩放、拖出解压缓存（默认 1 GiB 配额 LRU）；LZ4 frame 只读（单条目、XXH32 与首帧头校验）。
- 已知边界：RAR 未注册；BZ2 / XZ / ZST 及 TAR.* 为只读；LZ4 仅读取、无写入；纯 Rust 变体的 Zstd 编码不可用（显式跳过）；7z 仅自生成/自测试覆盖（外部互操作矩阵见 v0.2 报告）；插件 CLI 未覆盖全部协议错误码；Shell 集成与拖出缓存以 Windows 11 实测为主，macOS / Linux 仅代码与单测覆盖；无安装包与代码签名；未在 GitHub Actions runner 上实跑 CI。
- 下一步 v0.4：文本/十六进制预览、MOTW、批量增强、并行与背压队列、三平台安装包与签名、可访问性首测，详见 [版本路线](docs/design/08-ai-delivery-plan.md)。
- 详细设计见 [最终总览](docs/00-final-overview.md) 与 [设计文档索引](docs/design/README.md)；实测与缺陷记录见 [v0.3 验收测试报告](docs/v0.3-test-report.md)、[v0.2 验收测试报告](docs/v0.2-test-report.md)、[v0.1 验收测试报告](docs/v0.1-test-report.md) 与 [CHANGELOG.md](CHANGELOG.md)。

## 快速开始

要求 Rust 1.93+（实测工具链 1.101.0）。Windows 本地可先执行 `. .\scripts\rust-env.ps1` 载入仓库约定的工具链路径；Linux / macOS 使用系统 Rust 工具链即可（`scripts/rust-env.sh` 为对应入口）。

```powershell
# 构建默认高性能变体（HP）
cargo build --release -p tuckvyn-cli
target\release\tuckvyn.exe formats
target\release\tuckvyn.exe create -o out.zip .\src --json
target\release\tuckvyn.exe extract out.zip -C .\out

# 纯 Rust 变体
cargo build --release -p tuckvyn-cli --no-default-features --features mode-rust

# 桌面壳（CPUI，单窗口最小可用）
cargo run -p tuckvyn-desktop
```

CLI 子命令：`create` / `list` / `extract` / `test` / `info` / `formats` / `version` / `browse` / `cat` / `plugins` / `shell`，以及 `extract-smart`（由 `extract --smart` 取代探测路径）；退出码 `0` 成功、`1` 操作失败、`2` 用法错误、`3` 部分条目失败。常用新选项：`extract --smart`、`list|browse|extract|test --encoding auto|gbk|cp437|utf-8|...`、`test --report-json FILE --report-txt FILE`（详见 `tuckvyn <cmd> --help` 与 v0.3 发布说明）。密码优先通过 `--password-stdin` 或环境变量 `TUCKVYN_PASSWORD` 提供（旧拼写 `TUCKUYN_PASSWORD` 作为 deprecated 别名仍兼容；显式 `--password`/`--password-stdin` > `TUCKVYN_PASSWORD` > `TUCKUYN_PASSWORD`），避免落在 shell 历史与进程列表中。环境变量统一前缀 `TUCKVYN_*`，旧 `TUCKUYN_*` 为兼容别名。

```powershell
# 智能解压与编码检测（v0.3）
target\release\tuckvyn.exe extract archive.zip --smart -C .\out --encoding auto
target\release\tuckvyn.exe test archive.zip --report-json report.json --report-txt report.txt
target\release\tuckvyn.exe shell status
```

## 功能 TODO

### 内核与基础能力

- [x] 建立 `Tuckvyn` 工作区、错误模型、基础配置、日志脱敏与任务状态模型（v0.1）
- [x] 落地编解码复用分层：API 契约、共享纯 Rust 算法、高性能/纯 Rust 两套 provider、模式装配与一致性套件（v0.1）
- [x] 自研解压计划器与安全写入管道：路径校验、链接策略、配额、临时目录、原子提交（v0.1）
- [x] 实现可取消（取消令牌）与可见进度模型（v0.1）；[ ] 可背压任务队列与并行解压调度
- [ ] 建立跨平台文件系统/权限/句柄抽象与安全测试基座（`tuckvyn-platform` 基础抽象已建，平台专项扩展待办）

### 格式支持

- [x] ZIP 读写（store / deflate / zstd、ZIP64、AES-256 加密、ZipCrypto 读取）与结构测试（v0.1）；[ ] ZIP 分卷读写
- [x] TAR / TAR.GZ / GZ 读写，TAR.BZ2 / TAR.XZ / TAR.ZST / BZ2 / XZ / ZST 只读（v0.1）；[x] LZ4 frame 只读（v0.3）；[ ] BZ2/XZ/ZST/LZ4 写入
- [x] 7z 读写（LZMA2、AES-256）与损坏/加密语料测试（v0.1）；[ ] 7z 包内编辑
- [ ] RAR 只读（含固实、分卷、加密头场景的兼容性验证）
- [ ] 有限 ZIP 结构修复
- [x] 加密归档基础与密码输入：ZIP / 7z AES-256、密码来源优先级、密码不回显不落日志（v0.1）；[ ] 密码本

### 桌面体验

- [x] CPUI 单窗口最小桌面壳：创建 / 列表 / 解压 / 测试基础操作与进度显示（v0.1）
- [ ] 文本/十六进制预览；[x] 归档条目名称编码自动检测与手动覆盖（v0.3）
- [x] 智能解压（v0.3）；[x] 拖出解压缓存基线（v0.3）；[ ] 拖入创建
- [x] Shell 右键与打开方式基础集成（Windows 用户级 verbs、Linux XDG、macOS 模板，v0.3）；[ ] macOS Finder 扩展等完整集成
- [x] 深色/浅色/跟随系统主题、高 DPI 文本缩放（v0.3）；[ ] 无障碍、完整键盘操作
- [ ] 图片预览、批量操作、哈希清单、便携模式
- [ ] 流式拖出、包内编辑等低临时空间路径（按安全门槛逐步开放）

### 自动化与扩展

- [x] 命令行接口：`create` / `list` / `extract` / `test` / `info` / `formats` / `version`、`--json`、退出码契约（v0.1）；`browse` / `cat`（v0.2）；`plugins` / `shell` 与 `extract --smart`、`--encoding`、测试报告导出（v0.3）；[ ] 批量任务
- [x] 插件体系：内置插件 + 外部插件（`plugin.toml` 清单、JSON-Lines 协议 v1、`plugins list|enable|disable|test`，v0.2）
- [ ] 只读与可选写入的 MCP 接口
- [ ] 自解压归档读取、媒体元数据等远期能力

> 功能优先级、目标版本、取舍理由与不做清单以 [功能规划](docs/design/07-feature-plan.md) 与 [版本路线](docs/design/08-ai-delivery-plan.md) 为准。

## 大致计划

| 阶段 | 目标 | 关键交付 |
|---|---|---|
| M0 / Spike | 验证高风险假设 | 编解码性能与互通基准、平台能力验证、纯 Rust 达标度、文件系统与恢复机制（v0.1 实测见测试报告） |
| v0.1 内部 alpha（**已完成，2027-01-02**） | 打通内核 | 工作区、编解码分层、安全管道、ZIP/TAR/7z 基础读写、CLI、CPUI 最小桌面壳、验收套件与性能基线 |
| v0.2 公开 alpha | 建立公开预览 | 主要格式读写、RAR 只读、加密基础、纯 Rust 预览构建、首轮外部验证 |
| v0.3–v0.5 | 日常可用基座 | 文本/十六进制预览、Shell 集成、智能解压、拖出缓存、编码检测、测试、并行解压、CLI beta、无障碍与稳定性 |
| v1.0 GA | 日常基线 | 批量、Shell 完整集成、MOTW、CLI GA、双模式发布、ZIP/7z 读写与 RAR 只读 |
| v1.1–v1.2 | 增强与收敛 | 包内编辑、图片预览、流式拖出、分卷、便携、密码本、哈希清单；纯 Rust 指标复测 |
| v2.0 | 远期能力 | 7z 包内编辑、MCP、SFX 读取、有限修复、媒体元数据等 |

- 计划按“先验证、再实现、每阶段可验收”的方式推进；每个版本门槛与验收标准见 [MVP](docs/design/01-mvp.md)、[路线与测试](docs/design/05-roadmap-and-testing.md)。
- 周期与 AI 活跃工时仅为估算，不是承诺：v1.0 约 697 AI 活跃小时，日历低/中/高约 14.0/18.0/25.0 周；至 v2.0 约 1,168 小时。详见 [08-ai-delivery-plan.md](docs/design/08-ai-delivery-plan.md)。
- 纯 Rust 成为默认构建是**条件目标**（最早 v1.3，最晚 v2.0 评估），需通过性能与兼容性门槛；未达标时保持高性能模式为默认。

## 架构一览

- **双模式构建**：每个平台发布两个一等变体——`Tuckvyn`（高性能，默认）与 `Tuckvyn-rust`（纯 Rust）。模式由互斥 feature `mode-hp`/`mode-rust` 决定；不支持的算法在能力表中明确标注，不做静默降级。
- **编解码核心可复用**：
  - `tuckvyn-codec`：纯 API 契约、能力与错误类型；
  - `tuckvyn-codec-common`：共享纯 Rust 算法，按算法 feature 启用；
  - `tuckvyn-codec-hp` / `tuckvyn-codec-rust`：两套 provider；
  - `tuckvyn-codec-suite`：唯一的模式装配与默认 provider 入口；
  - `tuckvyn-codec-conformance`：仅开发期使用的双 provider 差分验证。
- **依赖方向**：桌面壳/CLI/MCP → `tuckvyn-app` → 格式/安全/核心；格式层只依赖 `tuckvyn-codec` API，由 app 注入 provider；产品构建从不直接依赖两个 provider。外部项目可按需复用 API、共享算法与套件，不必引入桌面壳。
- **产品模块族（实际 crate 路径）**：`apps/tuckvyn-desktop`（UI 壳）、`crates/tuckvyn-app`（应用服务与装配根）、`crates/tuckvyn-core`、`crates/tuckvyn-format`（注册表）与 `crates/format/tuckvyn-format-*`（zip / tar / stream / sevenz）、`crates/codec/tuckvyn-codec*`（六 crate）、`crates/tuckvyn-security`、`crates/tuckvyn-platform`、`crates/tuckvyn-cli`、`crates/tuckvyn-testkit`、`crates/tuckvyn-acceptance`（仅测试）；`tuckvyn-io`、`tuckvyn-mcp` 为后续规划模块。

详见 [总体架构](docs/design/02-architecture.md)、[安全与格式](docs/design/03-security-and-formats.md)、[双模式设计](docs/design/06-dual-mode.md) 与 [编解码核心复用分层](docs/design/09-codec-core-reuse.md)。

## 文档入口

- [最终总览](docs/00-final-overview.md)：研究结论、市场格局、v1.0 范围、架构要点与风险
- [文档总索引](docs/README.md)：全部文档、评审记录与版本约定
- [设计索引](docs/design/README.md)：设计主干与一页结论
- [AI 交付计划](docs/design/08-ai-delivery-plan.md)：版本路线、WBS、日历与预算假设
- [技术预研](docs/design/tech-research.md)：编解码与平台能力证据、Spike 清单
- [v0.3 验收测试报告](docs/v0.3-test-report.md) / [v0.2 验收测试报告](docs/v0.2-test-report.md) / [v0.1 验收测试报告](docs/v0.1-test-report.md)：双变体实测数字、性能基线、安全语料、缺陷与未验证项
- [CHANGELOG](CHANGELOG.md)：版本变更记录

## 参与与边界

- 当前阶段欢迎对 v0.1 实现、安全策略、架构假设与后续版本验收标准提出评审意见。
- 设计文档中的性能、互通与平台能力数字均为目标或基线实测值，不构成产品承诺；未验证项均已在 v0.1 测试报告或 Spike 清单中显式登记。
- 本文档只描述本项目；仓库不复制第三方产品代码，不使用第三方产品名称或图标作为自身标识。
